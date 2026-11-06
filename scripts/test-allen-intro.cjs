// The retained URL must be safe for older cached HTML, including a stored Yes.
const {readFileSync} = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const {test} = require('node:test');
const source = readFileSync(process.argv[2] || 'public/js/allen-intro.js','utf8');
for (const choice of [undefined, 'yes', 'no']) test(`retired popup stays removed for saved choice ${choice}`, () => {
  const keys = ['aien-allen-intro-consent','aien-allen-intro-seen','aien-allen-intro-twclid'];
  const values = new Map([['allen.key','keep-chat-memory'], ...keys.map(k=>[k,choice])]);
  let removed = 0;
  const storage = {removeItem(k){values.delete(k)}};
  const document = {getElementById(){return {remove(){removed++}}}, querySelectorAll(){return [{remove(){removed++}}]}};
  const context = {document, localStorage:storage, sessionStorage:storage, fetch(){assert.fail('must not make a request')}, window:{}};
  vm.runInNewContext(source, context);
  assert.equal(removed,2);
  assert.equal(values.get('allen.key'),'keep-chat-memory');
  keys.forEach(k=>assert.ok(!values.has(k)));
  assert.equal(context.window.twq,undefined);
  assert.ok(!source.includes('uwt.js'));
});
