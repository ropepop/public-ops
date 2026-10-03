const fs=require('fs');
const root=process.argv[2];
const ts=require(root+'/node_modules/typescript');
const source=ts.createSourceFile('index.ts',fs.readFileSync(root+'/src/index.ts','utf8'),ts.ScriptTarget.Latest,true);
const objects=[],tables=[];
for(const statement of source.statements){
 if(!ts.isVariableStatement(statement))continue;
 for(const d of statement.declarationList.declarations){
  const c=d.initializer;if(!c||!ts.isCallExpression(c))continue;
  const kind=c.expression.getText(source);if(!['t.object','table'].includes(kind))continue;
  const fields=c.arguments[1].properties.map(p=>({name:p.name.getText(source),type:p.initializer.getText(source)}));
  if(kind==='t.object')objects.push({key:d.name.getText(source),name:c.arguments[0].text,fields});
  else tables.push({name:d.name.getText(source),public:/public:\s*true/.test(c.arguments[0].getText(source)),scheduled:/scheduled:/.test(c.arguments[0].getText(source)),fields});
 }
}
process.stdout.write(JSON.stringify({objects,tables},null,2));
