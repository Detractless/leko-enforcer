"""Dispatch complete recordings through existing voice-turn controls."""
import json
import time

from .capture_adapter import CaptureAdapter
from .integration import confirm_limited_turn, finish_background
from ..parakeet_fallback import maybe_retry_with_parakeet
from voice.session.turn_context.context import note_audio


def handle_captured_speech(controller, audio, token, voice, record_voiceprint, confirmation, is_filler):
    detector = getattr(controller.turn_manager, 'detector', None)
    background = detector.take(audio) if isinstance(detector, CaptureAdapter) else None
    if token is None:
        if background:
            background[0].cancel()
        return
    turn_id = controller._capture_turn_id or controller.session_log.new_turn_id()
    controller._capture_turn_id = None
    if audio is None or not len(audio):
        if background:
            background[0].cancel()
        controller.session_log.append('turn_outcome', turn_id, outcome='empty_capture')
        controller.turn_manager.finish_response(token)
        if controller.args.ui:
            controller.bridge.emit_state('idle')
        return

    def execute_turn(seq):
        if not controller.args.ui:
            controller.bridge.emit_state('thinking', 'Transcribing...')
        try:
            diagnostics = controller.turn_manager.take_turn_diagnostics(audio)
            print('[Audio turn] ' + json.dumps(diagnostics, default=str, sort_keys=True), flush=True)
            controller.session_log.append('audio_capture', turn_id, diagnostics=diagnostics)
        except Exception:
            pass
        started = time.perf_counter()
        result = 'error'
        preview_visible = False

        def show_partial(raw):
            nonlocal preview_visible
            preview = voice.normalize_written_text(raw)
            # Match the WebView's 105 UTF-16 code unit collapse threshold.
            if len(preview.encode('utf-16-le')) <= 210:
                return
            with controller.turn_manager.response_lock:
                if controller.worker.is_superseded(seq):
                    return
                controller.bridge.emit({'type': 'state', 'state': 'thinking', 'query': preview,
                                        'label': 'Finishing transcription…'})
                if not preview_visible:
                    controller.session_log.append('transcript_preview', turn_id,
                                                  elapsed_seconds=round(time.perf_counter() - started, 3))
                preview_visible = True

        def dismiss_preview():
            if preview_visible:
                with controller.turn_manager.response_lock:
                    if not controller.worker.is_superseded(seq):
                        controller.bridge.emit({'type': 'card_dismiss'})

        try:
            if controller.worker.is_superseded(seq):
                if background:
                    background[0].cancel()
                return
            if background:
                preview_allowed = controller.args.ui and not background[1] and not getattr(controller, '_limited_query', None)
                text, limited = finish_background(audio, background, voice.transcribe_audio,
                                                  voice.normalize_written_text, show_partial if preview_allowed else None)
            else:
                text, limited = voice.transcribe_audio(audio), False
            if not limited:
                text = maybe_retry_with_parakeet(
                    audio,
                    text,
                    force=bool(getattr(controller, 'force_parakeet_retry', False)),
                )
            note_audio(audio)
            result = 'text' if text else 'empty'
        except Exception as exc:
            dismiss_preview()
            controller.session_log.append('stt_error', turn_id, error={'type': type(exc).__name__, 'message': str(exc)})
            raise
        finally:
            elapsed = time.perf_counter() - started
            print(f'[STT] elapsed={elapsed:.2f}s result={result}', flush=True)
        controller.session_log.append('stt_result', turn_id, text=text or '', result=result, elapsed_seconds=round(elapsed, 3))
        if controller.worker.is_superseded(seq):
            controller.session_log.append('turn_outcome', turn_id, outcome='superseded')
            return
        if limited and getattr(controller.conversation, 'pending', None):
            controller.conversation.cancel()
        text, confirmed_limit = confirm_limited_turn(controller, text, limited, confirmation)
        if text is None:
            controller.session_log.append('turn_outcome', turn_id, outcome='limit_confirmation_pending')
            return
        print(f'\n[Transcribed]: {json.dumps(text or "", ensure_ascii=False)}', flush=True)
        if not text:
            dismiss_preview()
            controller.session_log.append('turn_outcome', turn_id, outcome='empty_transcript')
            if controller.args.ui:
                controller.bridge.emit_state('idle')
            return
        if confirmation(text) is None and is_filler(text):
            dismiss_preview()
            print('[Turn Guard]: Dropped an isolated filler transcript.', flush=True)
            controller.session_log.append('turn_outcome', turn_id, outcome='filtered_filler')
            if controller.args.ui:
                controller.bridge.emit_state('idle')
            return
        if not confirmed_limit:
            record_voiceprint(audio, text)
        if controller.args.ui:
            controller.bridge.emit_thinking(text)
            controller.conversation.mark_thinking(3.0)
        voice.process_query(text, controller.args.settings, bridge=controller.bridge, conversation=controller.conversation,
                            is_cancelled=lambda: controller.worker.is_superseded(seq),
                            preserve_pending_on_cancel=controller.args.ui, session_log=controller.session_log,
                            turn_id=turn_id, input_source='voice')
    controller.submit_response(execute_turn, token)
