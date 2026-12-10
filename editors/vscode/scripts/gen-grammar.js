// Generates syntaxes/lang0.tmLanguage.json from the language's own tables:
//   lang0/كلمات.txt (through scripts/words.cjs)
// Run after changing keywords:  node scripts/gen-grammar.js
const fs = require('fs');
const path = require('path');
const { kws, w, wn, builtins: builtinNames } = require(path.join(__dirname, '..', '..', '..', 'scripts', 'words.cjs'));
const spell = (...names) => names.flatMap((n) => kws[n] || []);

// Allow harakat / tatweel after every letter (عرف == عرّف).
const MARKS = '[\\u0640\\u064B-\\u065F\\u0670]*';
const esc = (c) => c.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const word = (w) => [...w].map((c) => esc(c) + MARKS).join('');
const alt = (words) =>
  '(?:' + [...new Set(words)].sort((a, b) => b.length - a.length).map(word).join('|') + ')';
const L = '[\\p{L}\\p{M}\\p{N}_]';
const bounded = (words) => `(?<!${L})${alt(words)}(?!${L})`;

const builtins = builtinNames();
const alef = (x) => x.replace(/[أإآ]/g, 'ا');

const decl = spell('Let', 'Const', 'Define', 'Modify', 'Type', 'Either', 'Use', 'Has');
const control = spell('If', 'Else', 'While', 'Repeat', 'For', 'Break', 'Continue', 'Return', 'Match', 'Case', 'Try', 'Times');
const opwords = spell('And', 'Or', 'Not', 'Within', 'Equals', 'Less', 'More', 'No', 'Who', 'Gives');
const preps = spell('In', 'From', 'To', 'Down', 'With', 'On', 'At', 'About');
const consts = spell('True', 'False');
const other = spell('Say', 'Success', 'Fail', 'List', 'Dict', 'Await', 'Unsafe');

const digit = '[0-9\\u0660-\\u0669\\u06F0-\\u06F9]';
const grammar = {
  $schema: 'https://raw.githubusercontent.com/martinring/tmlanguage/master/tmlanguage.json',
  name: 'اللغة',
  scopeName: 'source.lang0',
  patterns: [
    { include: '#comment' },
    { include: '#string' },
    { include: '#definition' },
    { include: '#comparison' },
    { include: '#none' },
    { include: '#number' },
    { include: '#keywords' },
    { include: '#builtins' },
    { include: '#operators' },
  ],
  repository: {
    comment: {
      patterns: [
        { name: 'comment.line.double-dash.lang0', match: '--.*$' },
        { name: 'comment.line.number-sign.lang0', match: '#.*$' },
      ],
    },
    string: {
      name: 'string.quoted.double.lang0',
      begin: '"',
      end: '"|$',
      patterns: [
        { name: 'constant.character.escape.lang0', match: '\\\\.|\\{\\{|\\}\\}' },
        {
          name: 'meta.interpolation.lang0',
          begin: '\\{',
          end: '\\}|$',
          beginCaptures: { 0: { name: 'punctuation.section.interpolation.begin.lang0' } },
          endCaptures: { 0: { name: 'punctuation.section.interpolation.end.lang0' } },
          patterns: [{ include: '$self' }],
        },
      ],
    },
    // عرف NAME / نوع NAME / ليكن NAME / ثابت NAME : colour the defined name.
    definition: {
      patterns: [
        {
          match: `(?<!${L})(${alt(spell('Define', 'Modify'))})\\s+(${L}+)`,
          captures: { 1: { name: 'keyword.declaration.function.lang0' }, 2: { name: 'entity.name.function.lang0' } },
        },
        {
          match: `(?<!${L})(${alt(spell('Type'))})\\s+(${L}+)`,
          captures: { 1: { name: 'keyword.declaration.type.lang0' }, 2: { name: 'entity.name.type.lang0' } },
        },
        {
          match: `(?<!${L})(${alt(spell('Let'))})\\s+(${L}+)`,
          captures: { 1: { name: 'keyword.declaration.lang0' }, 2: { name: 'variable.other.definition.lang0' } },
        },
        {
          match: `(?<!${L})(${alt(spell('Const'))})\\s+(${L}+)`,
          captures: { 1: { name: 'keyword.declaration.lang0' }, 2: { name: 'variable.other.constant.lang0' } },
        },
      ],
    },
    // لا يقل عن / لا يزيد عن / لا يساوي / أكبر من / أصغر من
    comparison: {
      patterns: [
        {
          name: 'keyword.operator.comparison.lang0',
          match: `(?<!${L})${word(w('kw.no'))}\\s+${alt(spell('Equals', 'Less', 'More'))}(?:\\s+${word(w('kw.about'))})?(?!${L})`,
        },
        {
          name: 'keyword.operator.comparison.lang0',
          match: `(?<!${L})${alt(['cmp.greater', 'cmp.smaller'].flatMap((id) => [wn(id), alef(wn(id))]))}\\s+${word(w('kw.from'))}(?!${L})`,
        },
      ],
    },
    none: {
      name: 'constant.language.none.lang0',
      match: `(?<!${L})${word(w('kw.no'))}\\s+${word(w('ctx.nothing'))}(?!${L})`,
    },
    number: {
      name: 'constant.numeric.lang0',
      match: `(?<!${L})${digit}+(?:[.\\u066B]${digit}+)?(?!${L})`,
    },
    keywords: {
      patterns: [
        { name: 'constant.language.boolean.lang0', match: bounded(consts) },
        { name: 'keyword.declaration.lang0', match: bounded(decl) },
        { name: 'keyword.control.lang0', match: bounded(control) },
        { name: 'keyword.operator.word.lang0', match: bounded(opwords) },
        { name: 'keyword.other.preposition.lang0', comment: 'الكلمات (بالحرف): ' + [...new Set(preps)].join(' '), match: bounded(preps) },
        { name: 'keyword.other.lang0', match: bounded(other) },
      ],
    },
    builtins: {
      name: 'support.function.builtin.lang0',
      match: bounded(builtins),
    },
    operators: {
      patterns: [
        { name: 'keyword.operator.arithmetic.lang0', match: '\\+=|-=|\\*=|/=|%=|//|[+\\-*/%^×÷]' },
        { name: 'keyword.operator.comparison.lang0', match: '==|!=|<=|>=|[<>≤≥≠]' },
        { name: 'keyword.operator.assignment.lang0', match: '=' },
      ],
    },
  },
};

// Block openers of language-configuration.json: the same table, so a re-spelled keyword still indents.
const confPath = path.join(__dirname, '..', 'language-configuration.json');
const opener = '^\\s*' + alt(spell('If', 'Else', 'While', 'Repeat', 'For', 'Define', 'Modify', 'Match', 'Case', 'Type')) + '(\\s.*)?$';
const conf = JSON.parse(fs.readFileSync(confPath, 'utf8'));
conf.indentationRules = { increaseIndentPattern: opener };
conf.onEnterRules = [{ beforeText: opener, action: { indent: 'indent' } }];
fs.writeFileSync(confPath, JSON.stringify(conf, null, 2) + '\n');

fs.writeFileSync(
  path.join(__dirname, '..', 'syntaxes', 'lang0.tmLanguage.json'),
  JSON.stringify(grammar, null, 2) + '\n'
);
console.log(`grammar written: ${Object.keys(kws).length} keyword groups, ${builtins.length} builtins`);
