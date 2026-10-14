import sharp from 'sharp';
sharp.cache({memory:32,files:0,items:0});sharp.concurrency(1);
export async function processImage(input:Buffer):Promise<[Buffer,Buffer]> {
  try {
    const jpeg=input.subarray(0,3).equals(Buffer.from([0xff,0xd8,0xff]));
    const png=input.subarray(0,8).equals(Buffer.from('\x89PNG\r\n\x1a\n','latin1'));
    const webp=input.subarray(0,4).toString()==='RIFF'&&input.subarray(8,12).toString()==='WEBP';
    if(!jpeg&&!png&&!webp)throw Error();
    const image=sharp(input,{limitInputPixels:25_000_000,failOn:'error'}).rotate();
    const meta=await image.metadata();
    if(!meta.width||!meta.height||meta.width*meta.height>25_000_000||(meta.pages??1)>1)throw Error();
    const bytes=await image.clone().resize({width:1600,height:1600,fit:'inside',withoutEnlargement:true}).webp({quality:78}).toBuffer();
    const thumbnail=await image.clone().resize(192,192,{fit:'cover'}).webp({quality:60}).toBuffer();
    return [bytes,thumbnail];
  }catch{throw Error('invalid_image');}
}
