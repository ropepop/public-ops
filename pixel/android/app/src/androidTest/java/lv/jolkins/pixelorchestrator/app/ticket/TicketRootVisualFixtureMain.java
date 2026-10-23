package lv.jolkins.pixelorchestrator.app.ticket;

import android.os.Debug;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.hardware.HardwareBuffer;
import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.PrintStream;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.Arrays;
import java.util.List;

/** Synthetic pixels only. No capture, network, input, UI, or persistent fixture is created. */
public final class TicketRootVisualFixtureMain {
  private static void require(boolean value, String reason) {
    if (!value) throw new AssertionError(reason);
  }
  private static void paint(int[] p,int width,int left,int top,int right,int bottom,int color) {
    for(int y=top;y<bottom;y++)for(int x=left;x<right;x++)p[y*width+x]=color;
  }
  private static int[] detail() {
    int[] p=new int[192*288];Arrays.fill(p,0xffb0b0b0);
    paint(p,192,0,0,192,30,0xff30353a);paint(p,192,4,32,188,56,0xffbf4020);
    for(int y=56;y<136;y++)for(int x=32;x<160;x++)p[y*192+x]=((x/4+y/4)%2==0)?-1:0xff202020;
    paint(p,192,28,144,164,160,-1);
    for(int x=36;x<156;x+=12)paint(p,192,x,148,x+4,152,0xff202020);
    for(int i=0;i<9;i++){p[(9+i)*192+169+i]=-1;p[(9+i)*192+177-i]=-1;}
    return p;
  }
  private static int[] dates() {
    // Independent public seven-pixel numeral fixture; never uses captured ticket content.
    String[] glyphs={
      ".###./##.##/##.##/##.##/##.##/##.##/.###.",
      "..##./.###./..##./..##./..##./..##./.####",
      ".###./##.##/...##/..##./.##../##.../#####",
      "####./...##/...##/.###./...##/...##/####.",
      "...##/..###/.#.##/##.##/#####/...##/...##"
    };
    String text="01.04.2031-30.04.2031";
    int[] p=new int[576*112];Arrays.fill(p,-1);
    for(int i=0;i<text.length();i++) {
      char c=text.charAt(i);if(c<'0'||c>'4')continue;
      String[] rows=glyphs[c-'0'].split("/");
      for(int y=0;y<7;y++)for(int x=0;x<5;x++)if(rows[y].charAt(x)=='#')p[(36+y)*576+12+i*12+x]=0xff000000;
    }
    return p;
  }
  private static int[] fullList() throws Exception {
    // Generated from the existing muted-thin date/list host fixture, never phone pixels.
    try(InputStream input=TicketRootVisualFixtureMain.class.getResourceAsStream("/ticket_full_list.png")) {
      require(input!=null,"full list resource");
      Bitmap image=BitmapFactory.decodeStream(input);
      require(image!=null,"full list image");
      try {
        require(image.getWidth()==384&&image.getHeight()==576,"full list production dimensions");
        int[] pixels=new int[384*576];image.getPixels(pixels,0,384,0,0,384,576);
        return pixels;
      } finally { image.recycle(); }
    }
  }
  public static void main(String[] args) {
    // RuntimeInit can redirect System streams to logcat; this CLI contract uses its real pipes.
    System.setOut(new PrintStream(new FileOutputStream(FileDescriptor.out), true));
    System.setErr(new PrintStream(new FileOutputStream(FileDescriptor.err), true));
    try {
      run();
    } catch (Throwable failure) {
      failure.printStackTrace(System.err);
      System.exit(1);
    }
  }

  private static void run() throws Exception {
    int[] detail=detail(),dates=dates();
    TicketVisualActionClassifier.Result dateProof=TicketVisualActionClassifier.classifyCurrent(null);
    java.time.Instant dateAt=java.time.Instant.parse("2031-04-15T12:00:00Z");
    long coldStart=System.nanoTime();
    TicketVisualActionClassifier.Result first=TicketVisualActionClassifier.classify(detail);
    require(first.state.equals("activated_detail"),"detail state");
    require(first.backBounds!=null&&first.backBounds.wire().equals("159,0,187,26"),"close bounds");
    require(first.currentAnchor.matches("d_[0-9a-f]{28}"),"detail identity shape");
    List<TicketVisualDateGlyphRecognizer.DateRange> range=TicketVisualDateGlyphRecognizer.recognize(dates,576,112);
    require(range.size()==1,"date range count");
    require(range.get(0).from.toString().equals("2031-04-01")&&range.get(0).until.toString().equals("2031-04-30"),"date values");
    String anchor=range.get(0).anchor;
    TicketVisualActionClassifier.applyDetailValidity(dateProof,dates,dateAt);
    require(anchor.matches("[0-9a-f]{24}")&&anchor.equals(dateProof.detailCardAnchor),"date anchor");
    long coldUs=(System.nanoTime()-coldStart)/1000;
    int[] compact=new int[48*72];for(int y=0;y<72;y++)for(int x=0;x<48;x++)compact[y*48+x]=detail[y*4*192+x*4];
    require(TicketControlCodeVisualClassifier.classify(compact)==TicketControlCodeVisualClassifier.RAW_TICKET,"control state identity");
    String code=TicketControlCodeVisualClassifier.ticketCodeVisualSignature(compact);
    require(code.matches("[0-9a-f]{24}")&&code.equals(TicketControlCodeVisualClassifier.ticketCodeVisualSignature(compact.clone())),"code identity");
    require(TicketControlCodeVisualClassifier.classifyForCleanup(null)==TicketControlCodeVisualClassifier.UNKNOWN,"malformed cleanup");
    require(TicketVisualDateGlyphRecognizer.recognize(null,384,576).isEmpty(),"missing date input");
    require(TicketVisualActionClassifier.classify(null).state.equals("unknown"),"missing action input");
    long cpu=Debug.threadCpuTimeNanos();long[] samples=new long[32];
    for(int i=0;i<samples.length;i++) {
      long start=System.nanoTime();
      require(TicketVisualActionClassifier.classify(detail).wire().equals(first.wire()),"stable action");
      require(TicketVisualActionClassifier.classifyCurrent(detail).wire().equals(first.wire()),"detail-only parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(detail).isEmpty(),"no navigation authority");
      TicketVisualActionClassifier.applyDetailValidity(dateProof,dates,dateAt);
      require(dateProof.detailCardAnchor.equals(anchor),"stable date");
      samples[i]=(System.nanoTime()-start)/1000;
    }
    cpu=(Debug.threadCpuTimeNanos()-cpu)/1000;Arrays.sort(samples);
    int[] list=fullList();
    long listStart=System.nanoTime();
    TicketVisualActionClassifier.Result listFirst=TicketVisualActionClassifier.classify(list);
    String listWire=listFirst.wire();
    long listFirstUs=(System.nanoTime()-listStart)/1000;
    require(listFirst.state.equals("ticket_list"),"full list state");
    require(TicketVisualActionClassifier.selectedBottomNavigationTab(list).equals("tickets"),"full list selected route");
    String listAnchor=new TicketVisualDateGlyphRecognizer.DateRange(
      java.time.LocalDate.of(2099,9,23),java.time.LocalDate.of(2099,10,22),0).anchor;
    require(listFirst.cards.size()==1&&listFirst.cards.get(0).anchor.equals(listAnchor),"full list dated card");
    require(!listFirst.cards.get(0).latest,"future full list card is ineligible");
    require(listFirst.cards.get(0).registrationBounds!=null&&listFirst.discoveryBounds!=null,"full list unused opener");
    require(listFirst.sliderBounds==null&&listFirst.controlCodeBounds==null,"full list has no detail authority");
    long[] listSamples=new long[8];
    long listCpu=Debug.threadCpuTimeNanos(),listWall=System.nanoTime();
    for(int i=0;i<listSamples.length;i++) {
      long start=System.nanoTime();
      String actual=TicketVisualActionClassifier.classify(list).wire();
      listSamples[i]=(System.nanoTime()-start)/1000;
      require(actual.equals(listWire),"stable full list");
    }
    listWall=(System.nanoTime()-listWall)/1000;listCpu=(Debug.threadCpuTimeNanos()-listCpu)/1000;
    Arrays.sort(listSamples);
    verifySharedReadback();
    System.out.println("VISUAL_OK date="+anchor+" detail="+first.currentAnchor+" cold_us="+coldUs+" p95_us="+samples[30]+" cpu_us="+cpu+" java_heap_bytes="+(Runtime.getRuntime().totalMemory()-Runtime.getRuntime().freeMemory())+" native_heap_bytes="+Debug.getNativeHeapAllocatedSize()+" list_first_us="+listFirstUs+" list_p95_us="+listSamples[7]+" list_cpu_us="+listCpu+" list_wall_us="+listWall+" list_iterations="+listSamples.length);
  }

  private static Bitmap syntheticBitmap(boolean hardware) {
    Bitmap source=Bitmap.createBitmap(32,48,Bitmap.Config.ARGB_8888);
    if(!hardware)return source;
    try {
      Bitmap result=source.copy(Bitmap.Config.HARDWARE,false);
      require(result!=null,"synthetic hardware allocation");
      return result;
    } finally { source.recycle(); }
  }

  private static void verifySharedReadback() throws Exception {
    Class<?> owner=Class.forName(TicketRootHardwareH264CaptureMain.class.getName()+"$CapturedFrame");
    Constructor<?> constructor=owner.getDeclaredConstructor(Bitmap.class,Object.class,HardwareBuffer.class);
    constructor.setAccessible(true);
    Method read=owner.getDeclaredMethod("readableBitmap"),release=owner.getDeclaredMethod("releaseReadableBitmap"),
      retain=owner.getDeclaredMethod("retain"),close=owner.getDeclaredMethod("close");
    for(Method method:new Method[]{read,release,retain,close})method.setAccessible(true);
    for(boolean hardware:new boolean[]{false,true}) {
      Bitmap original=syntheticBitmap(hardware);
      Object frame=constructor.newInstance(original,null,null);
      boolean readerOpen=true,encoderOpen=false;
      try {
        retain.invoke(frame);encoderOpen=true;
        Bitmap readable=(Bitmap)read.invoke(frame);
        require(readable==read.invoke(frame),"one readable bitmap per capture");
        require((readable!=original)==hardware,"copy only hardware captures");
        require(readable.getConfig()==Bitmap.Config.ARGB_8888,"software readback format");
        release.invoke(frame);release.invoke(frame);
        require(readable.isRecycled()==hardware,"release software before encoder");
        require(!original.isRecycled(),"preserve original encoder bitmap");
        readerOpen=false;close.invoke(frame);
        require(!original.isRecycled(),"encoder reference remains owned");
        encoderOpen=false;close.invoke(frame);
        require(original.isRecycled(),"last encoder reference releases original");
      } finally {
        release.invoke(frame);
        if(readerOpen)close.invoke(frame);
        if(encoderOpen)close.invoke(frame);
        if(!original.isRecycled())original.recycle();
      }
    }
    Bitmap original=syntheticBitmap(true);
    Object frame=constructor.newInstance(original,null,null);
    Bitmap readable=(Bitmap)read.invoke(frame);
    close.invoke(frame);
    require(readable.isRecycled()&&original.isRecycled(),"final release cleans abandoned readback");
    Bitmap recycled=syntheticBitmap(false);recycled.recycle();
    for(Bitmap unavailable:new Bitmap[]{null,recycled}) {
      Object invalid=constructor.newInstance(unavailable,null,null);
      try {
        try { read.invoke(invalid);throw new AssertionError("unavailable bitmap accepted"); }
        catch(InvocationTargetException expected) {
          require(expected.getCause() instanceof IllegalStateException,"unavailable bitmap fails closed");
        }
      } finally { release.invoke(invalid);close.invoke(invalid); }
    }
  }
}
