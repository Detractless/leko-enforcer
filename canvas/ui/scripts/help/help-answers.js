// What the Help page says: a question or a problem, then the answer. Names in bold are written as they are on the screen.
const helpShelves={
 questions:{label:'Q&A',note:'question',answers:[
  ['How do I make a rule?','Open <b>Rule</b> on the left and drag a <b>Target rule</b> or a <b>Mod rule</b> onto the canvas. Then drag parts into the openings that match them. Click a round value to change it.'],
  ['What’s the difference between a target rule and a mod rule?','A target rule limits apps, websites or the whole computer. A mod rule changes how they look, like showing them in gray or hiding comments.'],
  ['How do I turn a rule on?','Click the rule, then press and hold <b>Hold to activate</b> in its details for 3.5 seconds. Until then it’s only a drawing. A manual rule then unlocks its switch, so you can turn it on and off. Other rules run by themselves.'],
  ['What are passes and seals?','A pass gives you access for a while, for example after a short wait. With several passes, you choose one. A seal makes the rule harder to change.'],
  ['Can one rule start another?','Yes. <b>Linked</b> runs a rule while another one is active or inactive. <b>Activate rule</b> starts another rule for a set time when you break this one.'],
  ['Can a rule apply only some of the time?','Yes. Put a <b>Schedule</b> part in the rule to choose its days and hours, or drop a condition on the rule’s name.'],
  ['What is a space?','A separate canvas with its own rules, for example one for work and one for home. Click the name at the top to switch or to make a new one.'],
  ['Can I move my rules to another computer?','Yes. Open the <b>⋯</b> menu at the top right and choose <b>Export spaces</b>. On the other computer, choose <b>Import spaces</b>.'],
  ['Are there keyboard shortcuts?','⌥⌘N adds a rule, ⌘Z undoes, ⇧⌘Z redoes, and Delete removes the selected part.']
 ]},
 problems:{label:'Troubleshooting',note:'trouble',answers:[
  ['My rule isn’t doing anything','Look at the word above the rule. If it says <b>Off</b>, click the rule and hold <b>Hold to activate</b>. A manual rule also has to be turned on with its switch.'],
  ['I can’t press “Hold to activate”','Something is still missing. Empty openings that need a part are red, and the gold lines in the rule’s details say what isn’t set yet.'],
  ['A part won’t go into my rule','Each part only fits the opening with its own name. A rule can have up to three passes, three penalties and one mod.'],
  ['I changed a rule, but it still works the old way','A running rule keeps its old settings until you hold <b>Hold to apply changes</b> in its details.'],
  ['I can’t stop or delete a rule','Turn a manual rule off with its switch. For other rules, choose <b>Stop rule</b> in the rule’s <b>⋯</b> menu. If the rule has a seal, the seal comes first.'],
  ['My rules are gone','Check the space name at the top, because each space has its own rules. If it’s the right one, click <b>Fit all rules</b> on the small map.'],
  ['I removed something by mistake','Press ⌘Z or click the undo arrow at the top right.']
 ]}
};
