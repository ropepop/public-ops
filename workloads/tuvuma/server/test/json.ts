import assert from 'node:assert/strict';
import {parseJSON,unsignedField} from '../src/json';

for(const text of ['{"value":"\\ud800"}','{"value":"\\udfff"}','{"value":1e999}','{"value":-1e999}','['.repeat(128)+'0'+']'.repeat(128)]) {
  assert.throws(()=>parseJSON(text),/request_failed/,'Reject invalid Unicode, nonfinite numbers and excessive depth');
}
assert.equal(parseJSON('['.repeat(127)+'0'+']'.repeat(127)).length,1);
assert.equal(parseJSON('{"text":"\\ud83d\\udccd \\\" \\\\ я"}').text,'📍 " \\ я');
assert.throws(()=>parseJSON(Buffer.from([0xc3,0x28])),TypeError,'Reject malformed UTF-8');
assert.throws(()=>parseJSON('{"unfinished":'),SyntaxError);
const value=parseJSON('{"value":18446744073709551615,"fraction":1.5,"exponent":1e3,"negative":-1}');
assert.equal(JSON.stringify(value),'{"value":18446744073709551615,"fraction":1.5,"exponent":1000,"negative":-1}');
assert.equal(unsignedField(value,'value'),18446744073709551615n);
for(const key of ['fraction','exponent','negative'])assert.equal(unsignedField(value,key),undefined);
console.log('PASS JSON depth, Unicode, UTF-8, finite numbers and exact unsigned integer provenance');
