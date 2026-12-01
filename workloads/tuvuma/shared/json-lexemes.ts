export function validJsonLexemes(text:string):boolean {
  let depth=0,quoted=false,escape=false,start=0;
  for(let i=0;i<text.length;i++) {
    const char=text[i];
    if(quoted) {
      if(escape)escape=false;
      else if(char==='\\')escape=true;
      else if(char==='"'){quoted=false;if(!(JSON.parse(text.slice(start,i+1)) as any).isWellFormed())return false;}
    } else if(char==='"'){quoted=true;start=i;}
    else if(char==='{'||char==='['){if(++depth>=128)return false;}
    else if(char==='}'||char===']')depth--;
    else if(char==='-'||char>='0'&&char<='9') {
      let end=i+1;while(end<text.length&&/[0-9.eE+-]/.test(text[end]))end++;
      if(!Number.isFinite(JSON.parse(text.slice(i,end))))return false;i=end-1;
    }
  }
  return true;
}
