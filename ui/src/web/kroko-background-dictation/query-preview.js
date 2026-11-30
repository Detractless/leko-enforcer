(function () {
  var bubble = document.getElementById('card-query');
  var scroller = document.getElementById('card-scroll');
  var full = '', expanded = false;
  var down = 'M2 4l4 4 4-4';
  var up = 'M2 8l4-4 4 4';
  function sync() { scroller.dispatchEvent(new Event('scroll')); }
  function draw() {
    var long = full.length > 105;
    bubble.replaceChildren();
    var text = document.createElement('span');
    text.textContent = expanded || !long ? full : full.slice(0, 105);
    bubble.appendChild(text);
    if (long && !expanded) {
      var ellipsis = document.createElement('span');
      ellipsis.setAttribute('aria-hidden', 'true');
      ellipsis.textContent = '…';
      bubble.appendChild(ellipsis);
    }
    if (long) {
      var button = document.createElement('button');
      button.className = 'card-query-more';
      button.type = 'button';
      button.setAttribute('aria-expanded', String(expanded));
      button.innerHTML = (expanded ? 'Show less ' : 'Show more ') +
        '<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><path d="' +
        (expanded ? up : down) + '"/></svg>';
      button.addEventListener('click', function (event) {
        event.stopPropagation();
        expanded = !expanded;
        draw();
      });
      bubble.appendChild(button);
    }
    sync();
  }
  window.__lekoQueryPreview = {
    set: function (value, keepExpanded) {
      full = value || '';
      expanded = Boolean(keepExpanded && expanded && full.length > 105);
      draw();
    },
    get: function () { return full; }
  };
})();
