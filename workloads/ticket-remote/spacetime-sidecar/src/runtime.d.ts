interface JSON {
  rawJSON(text:string):unknown;
  parse(text:string,reviver:(key:string,value:any,context:{source:string})=>any):any;
}
