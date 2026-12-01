package lv.jolkins.pixelorchestrator.app.ticket;

import android.os.Debug;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Rect;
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
public final class TicketVisualFixtureMain {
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
    int[] pixels=new int[576*112];Arrays.fill(pixels,-1);
    drawDate(pixels,576,"01.04.2031-30.04.2031",36,12,0xff000000);
    return pixels;
  }
  private static void drawDate(int[] pixels,int width,String text,int top,int left,int color) {
    // Independent public seven-pixel numerals, shared with the host's synthetic date fixture.
    String[] glyphs={
      ".###./##.##/##.##/##.##/##.##/##.##/.###.",
      "..##./.###./..##./..##./..##./..##./.####",
      ".###./##.##/...##/..##./.##../##.../#####",
      "####./...##/...##/.###./...##/...##/####.",
      "...##/..###/.#.##/##.##/#####/...##/...##",
      "#####/##.../##.../####./...##/...##/####.",
      ".###./##.../##.../####./##.##/##.##/.###.",
      "#####/...##/...##/..##./..##./.##../.##..",
      ".###./##.##/##.##/.###./##.##/##.##/.###.",
      ".###./##.##/##.##/.####/...##/...##/.###."
    };
    for(int i=0;i<text.length();i++) {
      char c=text.charAt(i);if(c<'0'||c>'9')continue;
      String[] rows=glyphs[c-'0'].split("/");
      for(int y=0;y<7;y++)for(int x=0;x<5;x++)if(rows[y].charAt(x)=='#')
        pixels[(top+y)*width+left+i*12+x]=color;
    }
  }
  private static int[] fullList() throws Exception {
    // Generated from the existing muted-thin date/list host fixture, never phone pixels.
    try(InputStream input=TicketVisualFixtureMain.class.getResourceAsStream("/ticket_full_list.png")) {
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

  private static int[] denseTextList(int[] list) throws Exception {
    Bitmap image=Bitmap.createBitmap(384,576,Bitmap.Config.ARGB_8888);
    try {
      image.setPixels(list,0,384,0,0,384,576);
      android.graphics.Canvas canvas=new android.graphics.Canvas(image);
      android.graphics.Paint paint=new android.graphics.Paint();
      paint.setColor(-1);canvas.drawRect(16,288,368,486,paint);
      paint.setColor(0xff707070);paint.setAntiAlias(true);paint.setTextSize(14f);
      paint.setTypeface(android.graphics.Typeface.create("sans-serif",android.graphics.Typeface.NORMAL));
      canvas.drawText("PUBLIC TRAVEL INFORMATION",24,168,paint);
      for(int y=308;y<=476;y+=14)canvas.drawText("GENERAL TERMS AND INFORMATION",24,y,paint);
      int[] pixels=new int[384*576];image.getPixels(pixels,0,384,0,0,384,576);
      return pixels;
    } finally { image.recycle(); }
  }
  public static void main(String[] args) {
    // RuntimeInit can redirect System streams to logcat; this CLI contract uses its real pipes.
    System.setOut(new PrintStream(new FileOutputStream(FileDescriptor.out), true));
    System.setErr(new PrintStream(new FileOutputStream(FileDescriptor.err), true));
    try {
      if (args.length == 1 && args[0].equals("--dates")) {
        int[] list = fullList();
        benchmark("full_list_dates", () -> require(!TicketVisualDateGlyphRecognizer.recognize(list,384,576).isEmpty(), "dated list"));
        System.out.println("SAMPLE_OK");
        return;
      }
      if (args.length == 1 && args[0].equals("--sampling")) {
        verifyGpuCropAndColors();
        benchmarkPictureSampling();
        System.out.println("SAMPLE_OK");
        return;
      }
      require(args.length==0||(args.length==1&&args[0].equals("--benchmark")),"fixture arguments");
      run(args.length==1);
    } catch (Throwable failure) {
      failure.printStackTrace(System.err);
      System.exit(1);
    }
  }

  private static void run(boolean benchmark) throws Exception {
    // Standalone Android fixtures need the system font map for text rendering.
    android.graphics.Typeface.class.getDeclaredMethod("loadPreinstalledSystemFontMap").invoke(null);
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
    if(benchmark)benchmarkStages(detail,dates,dateAt,list,listWire,anchor);
    verifyRecognitionWork();
    verifyGpuCropAndColors();
    verifyNativeSubmitInput();
    verifySharedReadback();
    System.out.println("VISUAL_OK date="+anchor+" detail="+first.currentAnchor+" cold_us="+coldUs+" p95_us="+samples[30]+" cpu_us="+cpu+" java_heap_bytes="+(Runtime.getRuntime().totalMemory()-Runtime.getRuntime().freeMemory())+" native_heap_bytes="+Debug.getNativeHeapAllocatedSize()+" list_first_us="+listFirstUs+" list_p95_us="+listSamples[7]+" list_cpu_us="+listCpu+" list_wall_us="+listWall+" list_iterations="+listSamples.length);
  }

  private interface Operation { void run(); }

  /** Each case has its own distribution; cheap/empty cases never dilute populated-list tails. */
  private static void benchmark(String name, Operation operation) {
    final int warmup=4,count=100;
    for(int i=0;i<warmup;i++)operation.run();
    long[] wall=new long[count],cpu=new long[count];
    for(int i=0;i<count;i++) {
      long wallStart=System.nanoTime(),cpuStart=Debug.threadCpuTimeNanos();
      operation.run();
      cpu[i]=(Debug.threadCpuTimeNanos()-cpuStart)/1000;
      wall[i]=(System.nanoTime()-wallStart)/1000;
    }
    Arrays.sort(wall);Arrays.sort(cpu);
    int p50=(count+1)/2-1,p95=(count*95+99)/100-1,last=count-1;
    System.out.println("VISUAL_BENCH case="+name+" warmup="+warmup+" iterations="+count+
      " wall_min_us="+wall[0]+" wall_p50_us="+wall[p50]+" wall_p95_us="+wall[p95]+" wall_max_us="+wall[last]+
      " cpu_min_us="+cpu[0]+" cpu_p50_us="+cpu[p50]+" cpu_p95_us="+cpu[p95]+" cpu_max_us="+cpu[last]);
  }

  private static void benchmarkStages(int[] detail,int[] dates,java.time.Instant dateAt,
    int[] list,String listWire,String dateAnchor) throws Exception {
    // Production's current/detail probes are 384x576; the older smoke fixture is 192x288.
    int[] fullDetail=new int[384*576];
    for(int y=0;y<576;y++)for(int x=0;x<384;x++)fullDetail[y*384+x]=detail[y/2*192+x/2];
    String detailWire=TicketVisualActionClassifier.classifyCurrent(fullDetail).wire();
    require(detailWire.startsWith("state=activated_detail "),"production detail fixture");
    benchmark("current_detail",()->{
      require(TicketVisualActionClassifier.classifyCurrent(fullDetail).wire().equals(detailWire),"current detail parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(fullDetail).isEmpty(),"current detail route");
    });
    String currentListWire=TicketVisualActionClassifier.classifyCurrent(list).wire();
    require(currentListWire.startsWith("state=ticket_list"),"current list fixture");
    benchmark("current_list",()->{
      require(TicketVisualActionClassifier.classifyCurrent(list).wire().equals(currentListWire),"current list parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(list).equals("tickets"),"current list route");
    });
    benchmark("full_list_thin",()->{
      require(TicketVisualActionClassifier.classify(list).wire().equals(listWire),"populated full list parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(list).equals("tickets"),"full list route");
    });
    // Public text is rendered before timing and cannot cover the known date, control or route.
    int[] dense=denseTextList(list);
    String denseDate=new TicketVisualDateGlyphRecognizer.DateRange(java.time.LocalDate.of(2099,9,23),
      java.time.LocalDate.of(2099,10,22),0).anchor;
    TicketVisualActionClassifier.Result denseProof=TicketVisualActionClassifier.classify(dense);
    require(denseProof.state.equals("ticket_list")&&denseProof.cards.size()==1&&
      denseProof.cards.get(0).anchor.equals(denseDate)&&!denseProof.cards.get(0).latest&&
      denseProof.cards.get(0).registrationBounds!=null&&
      denseProof.cards.get(0).registrationBounds.wire().equals("12,125,180,144")&&
      denseProof.discoveryBounds!=null&&denseProof.sliderBounds==null&&denseProof.controlCodeBounds==null,
      "dense public text preserves the one known future card and exact unused control");
    String denseWire=denseProof.wire();
    benchmark("full_list_dense_text",()->{
      require(TicketVisualActionClassifier.classify(dense).wire().equals(denseWire),"dense full list parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(dense).equals("tickets"),"dense list route");
    });
    benchmark("date_list_dense_text",()->{
      List<TicketVisualDateGlyphRecognizer.DateRange> actual=TicketVisualDateGlyphRecognizer.recognize(dense,384,576);
      require(actual.size()==1&&actual.get(0).anchor.equals(denseDate),"dense text has only the known validity pair");
    });
    int[] twoCards=list.clone();
    paint(twoCards,384,16,368,368,500,-1);
    paint(twoCards,384,16,352,368,368,0xffbf4020);
    paint(twoCards,384,24,430,360,468,0xffffa000);
    for(int y=0;y<9;y++)System.arraycopy(list,(205+y)*384,twoCards,(385+y)*384,384);
    TicketVisualActionClassifier.Result twoCardsProof=TicketVisualActionClassifier.classify(twoCards);
    require(twoCardsProof.state.equals("ticket_list")&&twoCardsProof.cards.size()==2&&
      twoCardsProof.cards.stream().allMatch(card->!card.latest&&card.registrationBounds!=null),
      "two complete future cards retain both candidates without latest authority");
    String twoCardsWire=twoCardsProof.wire();
    benchmark("full_list_two_cards",()->{
      require(TicketVisualActionClassifier.classify(twoCards).wire().equals(twoCardsWire),"two-card full list parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(twoCards).equals("tickets"),"two-card list route");
    });
    int[] ambiguous=list.clone();paint(ambiguous,384,20,72,196,76,0xffffa000);
    TicketVisualActionClassifier.Result ambiguousProof=TicketVisualActionClassifier.classify(ambiguous);
    require(ambiguousProof.cards.stream().noneMatch(card->card.latest)&&ambiguousProof.discoveryBounds==null&&
      ambiguousProof.sliderBounds==null&&ambiguousProof.controlCodeBounds==null&&
      ambiguousProof.ticketsTabBounds==null&&ambiguousProof.timeTicketsTabBounds==null,
      "ambiguous tabs cannot create latest authority");
    String ambiguousWire=ambiguousProof.wire();
    benchmark("full_list_ambiguous_tabs",()->{
      require(TicketVisualActionClassifier.classify(ambiguous).wire().equals(ambiguousWire),"ambiguous list parity");
    });
    java.time.LocalDate from=java.time.LocalDate.now(java.time.ZoneId.of("Europe/Riga")).withDayOfMonth(1);
    java.time.LocalDate until=from.plusMonths(2).minusDays(1);
    java.time.format.DateTimeFormatter format=java.time.format.DateTimeFormatter.ofPattern("dd.MM.uuuu",java.util.Locale.ROOT);
    String currentDates=from.format(format)+"-"+until.format(format);
    String currentAnchor=new TicketVisualDateGlyphRecognizer.DateRange(from,until,0).anchor;
    int[] eligible=list.clone();paint(eligible,384,24,205,350,214,-1);
    drawDate(eligible,384,currentDates,205,24,0xff707070);
    TicketVisualActionClassifier.Result eligibleProof=TicketVisualActionClassifier.classify(eligible);
    require(eligibleProof.state.equals("ticket_list")&&eligibleProof.cards.size()==1&&
      eligibleProof.cards.get(0).latest&&eligibleProof.cards.get(0).registrationBounds!=null&&
      eligibleProof.cards.get(0).anchor.equals(currentAnchor),"eligible dated card is uniquely latest");
    String eligibleWire=eligibleProof.wire();
    benchmark("full_list_eligible",()->{
      require(TicketVisualActionClassifier.classify(eligible).wire().equals(eligibleWire),"eligible list parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(eligible).equals("tickets"),"eligible list route");
    });
    int[] tied=twoCards.clone();
    paint(tied,384,24,205,350,214,-1);paint(tied,384,24,385,350,394,-1);
    drawDate(tied,384,currentDates,205,24,0xff707070);drawDate(tied,384,currentDates,385,24,0xff707070);
    TicketVisualActionClassifier.Result tiedProof=TicketVisualActionClassifier.classify(tied);
    require(tiedProof.state.equals("ticket_list")&&tiedProof.cards.size()==2&&
      tiedProof.cards.stream().allMatch(card->!card.latest&&card.registrationBounds!=null&&card.anchor.equals(currentAnchor)),
      "equal eligible start dates have no unique latest");
    String tiedWire=tiedProof.wire();
    benchmark("full_list_tied_dates",()->{
      require(TicketVisualActionClassifier.classify(tied).wire().equals(tiedWire),"tied dates remain ambiguous");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(tied).equals("tickets"),"tied list route");
    });
    int[] dark=list.clone();paint(dark,384,16,108,368,310,0xff30353a);
    paint(dark,384,24,250,360,288,0xffffa000);
    for(int y=205;y<214;y++)for(int x=24;x<350;x++)if(list[y*384+x]!=-1)dark[y*384+x]=list[y*384+x];
    TicketVisualActionClassifier.Result darkProof=TicketVisualActionClassifier.classify(dark);
    require(darkProof.state.equals("ticket_list")&&darkProof.cards.size()==1&&
      !darkProof.cards.get(0).latest&&darkProof.cards.get(0).registrationBounds!=null&&
      darkProof.cards.get(0).anchor.equals(new TicketVisualDateGlyphRecognizer.DateRange(
        java.time.LocalDate.of(2099,9,23),java.time.LocalDate.of(2099,10,22),0).anchor),"dark thin-date card preserves future ineligibility");
    String darkWire=darkProof.wire();
    benchmark("full_list_dark_thin",()->{
      require(TicketVisualActionClassifier.classify(dark).wire().equals(darkWire),"dark list parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(dark).equals("tickets"),"dark list route");
    });
    int[] registered=list.clone();paint(registered,384,12,118,370,424,-1);
    for(int x=48;x<280;x+=8)paint(registered,384,x,204,x+2,208,0xffc0c0c0);
    paint(registered,384,312,248,358,284,0xffffa000);paint(registered,384,48,264,232,268,0xff707070);
    paint(registered,384,24,296,360,334,0xffffa000);paint(registered,384,16,440,368,456,0xffbf4020);
    TicketVisualActionClassifier.Result registeredProof=TicketVisualActionClassifier.classify(registered);
    require(registeredProof.state.equals("ticket_list")&&registeredProof.cards.isEmpty()&&
      registeredProof.discoveryBounds!=null&&registeredProof.sliderBounds==null&&registeredProof.controlCodeBounds==null,
      "registered next-journey surface remains a list with a provisional opener only");
    String registeredWire=registeredProof.wire();
    benchmark("full_list_registered_no_date",()->{
      require(TicketVisualActionClassifier.classify(registered).wire().equals(registeredWire),"registered list parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(registered).equals("tickets"),"registered list route");
    });
    int[] unreadable=list.clone();paint(unreadable,384,24,205,350,214,-1);
    TicketVisualActionClassifier.Result unreadableProof=TicketVisualActionClassifier.classify(unreadable);
    require(unreadableProof.state.equals("ticket_list")&&unreadableProof.cards.isEmpty()&&
      unreadableProof.discoveryBounds!=null,"unreadable date never creates a dated card");
    String unreadableWire=unreadableProof.wire();
    benchmark("full_list_no_date",()->{
      require(TicketVisualActionClassifier.classify(unreadable).wire().equals(unreadableWire),"unreadable full list parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(unreadable).equals("tickets"),"unreadable list route");
    });
    String listDateAnchor=new TicketVisualDateGlyphRecognizer.DateRange(java.time.LocalDate.of(2099,9,23),
      java.time.LocalDate.of(2099,10,22),0).anchor;
    benchmark("date_list_thin",()->{
      List<TicketVisualDateGlyphRecognizer.DateRange> actual=TicketVisualDateGlyphRecognizer.recognize(list,384,576);
      require(actual.size()==1&&actual.get(0).anchor.equals(listDateAnchor),"standalone list date parity");
    });
    benchmark("date_detail",()->{
      List<TicketVisualDateGlyphRecognizer.DateRange> actual=TicketVisualDateGlyphRecognizer.recognize(dates,576,112);
      require(actual.size()==1&&actual.get(0).anchor.equals(dateAnchor),"standalone detail date parity");
    });
    benchmark("full_detail",()->{
      TicketVisualActionClassifier.Result result=TicketVisualActionClassifier.classify(fullDetail);
      TicketVisualActionClassifier.applyDetailValidity(result,dates,dateAt);
      require(result.state.equals("activated_detail")&&result.detailCardAnchor.equals(dateAnchor)&&
        Boolean.TRUE.equals(result.detailValidityCurrent),"full detail validity parity");
      require(TicketVisualActionClassifier.selectedBottomNavigationTab(fullDetail).isEmpty(),"full detail route");
    });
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

  private static void verifyRecognitionWork() throws Exception {
    Class<?> work=Class.forName(TicketUserDisplayCaptureMain.class.getName()+"$RecognitionWork");
    Method runtimeStat=work.getDeclaredMethod("runtimeStat",String.class);runtimeStat.setAccessible(true);
    require(runtimeStat.invoke(null,"codex.synthetic.unsupported")==null,"unsupported runtime stat stays absent");
    int[] coarse=detail(),pixels=new int[768*1152],validity=dates();
    for(int y=0;y<1152;y++)for(int x=0;x<768;x++)pixels[y*768+x]=coarse[y/4*192+x/4];
    // This source crop maps one-to-one into the existing 576x112 private validity strip.
    for(int y=0;y<112;y++)System.arraycopy(validity,y*576,pixels,(560+y)*768,576);
    Bitmap image=Bitmap.createBitmap(768,1152,Bitmap.Config.ARGB_8888);
    Rect crop = new Rect(0, 0, 768, 1152);
    try (TicketGpuFrameReadback gpu = new TicketGpuFrameReadback(crop)) {
      image.setPixels(pixels,0,768,0,0,768,1152);
      TicketFrameSamples frame = new TicketFrameSamples(image, () -> image, crop, gpu, TicketFrameSamples.Probe.TICKET, false);
      Object proof = TicketUserDisplayCaptureMain.classifyTicketActionVisualState(frame, false);
      java.lang.reflect.Field state=proof.getClass().getDeclaredField("state"),extra=proof.getClass().getDeclaredField("extraDiagnostic"),
        dateWork=proof.getClass().getDeclaredField("dateWorkDiagnostic");
      state.setAccessible(true);extra.setAccessible(true);dateWork.setAccessible(true);
      require(state.get(proof).equals("activated_detail"),"measured full Android recognition state");
      String measured=(String)extra.get(proof)+(String)dateWork.get(proof);
      String expected=new TicketVisualDateGlyphRecognizer.DateRange(java.time.LocalDate.of(2031,4,1),
        java.time.LocalDate.of(2031,4,30),0).anchor;
      require(measured.contains("detail_card="+expected),"measured full Android validity proof");
      long cpu=Long.parseLong((" "+measured).split(" recognizer_cpu_us=")[1].split(" ")[0]);
      require(cpu>0L,"real recognition reports thread CPU work");
      for(String name:new String[]{"recognizer_us","recognizer_cpu_us","normalize_us","normalize_cpu_us",
        "date_prepare_us","date_group_us","date_glyph_us","date_rows_us"}) {
        require(measured.matches(".*(?:^| )"+name+"=[0-9]+(?: |$).*"),"bounded numeric Android work field");
      }
      long group=Long.parseLong(measured.split(" date_group_us=")[1].split(" ")[0]);
      long glyph=Long.parseLong(measured.split(" date_glyph_us=")[1].split(" ")[0]);
      require(group>=glyph,"glyph work is a subset of complete component work");
      for(String[] stat:new String[][]{{"art.gc.gc-count","recognizer_gc_count="},{"art.gc.gc-time","recognizer_gc_ms="}}) {
        if(runtimeStat.invoke(null,stat[0])!=null)require(measured.contains(stat[1]),"available runtime stat is measured");
      }
    } finally { image.recycle(); }
  }

  private static void verifyGpuCropAndColors() {
    Rect crop = new Rect(40, 60, 360, 540);
    Bitmap source = Bitmap.createBitmap(400, 600, Bitmap.Config.ARGB_8888);
    Bitmap hardware = null;
    int[] colors = {0xffe0e8cf, 0xff109040, 0xff142056, 0xffc0a040};
    try (TicketGpuFrameReadback readback = new TicketGpuFrameReadback(crop)) {
      source.eraseColor(0xffff00ff);
      Canvas canvas = new Canvas(source);
      Paint paint = new Paint();
      for (int i = 0; i < colors.length; i++) {
        int left = crop.left + (i % 2) * crop.width() / 2;
        int top = crop.top + (i / 2) * crop.height() / 2;
        paint.setColor(colors[i]);
        canvas.drawRect(left, top, left + crop.width() / 2, top + crop.height() / 2, paint);
      }
      hardware = source.copy(Bitmap.Config.HARDWARE, false);
      for (TicketFrameSamples.Probe probe : TicketFrameSamples.Probe.values()) {
        TicketFrameSamples frame = new TicketFrameSamples(hardware, () -> {
          throw new AssertionError("opaque fixture unexpectedly copied the full screen");
        }, crop, readback, probe, true);
        require(frame.looksVisible(), "visible crop");
        checkSwatchCorners(frame.probe(), probe.width, colors);
        checkSwatchCorners(frame.sample(crop, 384, 576, false), 384, colors);
        checkSwatchCorners(frame.nativePixels(crop), crop.width(), colors);
      }
      for (android.graphics.ColorSpace.Named colorSpace : new android.graphics.ColorSpace.Named[]{
          android.graphics.ColorSpace.Named.SRGB, android.graphics.ColorSpace.Named.DISPLAY_P3}) {
        Bitmap translucent = Bitmap.createBitmap(400, 600, Bitmap.Config.ARGB_8888, true,
          android.graphics.ColorSpace.get(colorSpace));
        translucent.eraseColor(colorSpace == android.graphics.ColorSpace.Named.SRGB ? 0x7081a63d : 0xff81a63d);
        Bitmap exact = translucent.copy(Bitmap.Config.HARDWARE, false);
        try {
          int[] reads = {0};
          TicketFrameSamples frame = new TicketFrameSamples(exact, () -> {
            reads[0]++;
            return translucent;
          }, crop, readback, TicketFrameSamples.Probe.TICKET, false);
          int[] verified = frame.nativePixels(new Rect(40, 60, 42, 61));
          require(reads[0] == 1 && verified[0] == translucent.getPixel(40, 60),
            "native translucent and wide-color pixels retain Android's exact reading");
        } finally {
          exact.recycle();
          translucent.recycle();
        }
      }
    } finally {
      if (hardware != null) hardware.recycle();
      source.recycle();
    }
  }

  private static void benchmarkPictureSampling() throws Exception {
    Rect crop = new Rect(4, 200, 1077, 2421);
    Bitmap nativeSize = Bitmap.createBitmap(1080, 2424, Bitmap.Config.ARGB_8888);
    Bitmap hardware = null;
    try (TicketGpuFrameReadback gpu = new TicketGpuFrameReadback(crop)) {
      int[] list = fullList();
      Bitmap card = Bitmap.createBitmap(list, 384, 576, Bitmap.Config.ARGB_8888);
      try {
        new Canvas(nativeSize).drawBitmap(card, null, crop, new Paint(0));
      } finally { card.recycle(); }
      hardware = nativeSize.copy(Bitmap.Config.HARDWARE, false);
      final Bitmap captured = hardware;
      Rect strip = new Rect(25, 680, 1015, 980);
      for (TicketFrameSamples.Probe probe : TicketFrameSamples.Probe.values()) {
        int[] expectedStrip = new int[strip.width() * strip.height()];
        nativeSize.getPixels(expectedStrip, 0, strip.width(), strip.left, strip.top, strip.width(), strip.height());
        TicketFrameSamples actual = new TicketFrameSamples(captured, () -> {
          throw new AssertionError("opaque synthetic picture required a full software copy");
        }, crop, gpu, probe, true);
        require(Arrays.equals(expectedStrip, actual.nativePixels(strip)), "exact native strip");
        TicketFrameSamples reference = new TicketFrameSamples(nativeSize, () -> nativeSize, crop, gpu, probe, true);
        require(actual.looksVisible() == reference.looksVisible(), "same visibility");
        if (probe == TicketFrameSamples.Probe.TICKET) {
          String soft = TicketUserDisplayCaptureMain.classifyTicketActionVisualState(reference, false).extraDiagnostic;
          String fast = TicketUserDisplayCaptureMain.classifyTicketActionVisualState(actual, false).extraDiagnostic;
          require(soft.split(" probe_mode=")[0].equals(fast.split(" probe_mode=")[0]), "same list decisions and controls");
        } else {
          require(Arrays.equals(actual.probe(), reference.probe()), "same nearest popup samples");
        }
      }
      final int count = 40;
      long[][] times = new long[2][count];
      for (int i = -6; i < count; i++) {
        for (int j = 0; j < 2; j++) {
          int mode = (i + j) & 1;
          long start = System.nanoTime();
          Bitmap input = mode == 0 ? captured.copy(Bitmap.Config.ARGB_8888, false) : captured;
          try {
            TicketFrameSamples frame = new TicketFrameSamples(input, () -> {
              if (mode != 0) throw new AssertionError("hardware sampling copied the benchmark screen");
              return input;
            }, crop, gpu, TicketFrameSamples.Probe.TICKET, true);
            require(frame.looksVisible(), "visible benchmark list");
            frame.nativePixels(strip);
          } finally { if (mode == 0) input.recycle(); }
          if (i >= 0) times[mode][i] = (System.nanoTime() - start) / 1000L;
        }
      }
      for (int mode = 0; mode < 2; mode++) {
        Arrays.sort(times[mode]);
        System.out.println("SAMPLE_BENCH case=" + (mode == 0 ? "full_copy" : "gpu_regions") +
          " samples=" + count + " wall_p50_us=" + times[mode][19] + " wall_p95_us=" + times[mode][37]);
      }
      verifyActiveCadence(captured, nativeSize, crop, gpu);
    } finally {
      if (hardware != null) hardware.recycle();
      nativeSize.recycle();
    }
  }

  private static void verifyActiveCadence(Bitmap list, Bitmap software, Rect crop, TicketGpuFrameReadback gpu) {
    String listState = TicketUserDisplayCaptureMain.classifyTicketActionVisualState(new TicketFrameSamples(
      software, () -> software, crop, gpu, TicketFrameSamples.Probe.TICKET, false), false).state;
    require(listState.equals("ticket_list"), "known list for the active sequence");
    software.eraseColor(0xff404040);
    Bitmap empty = software.copy(Bitmap.Config.HARDWARE, false);
    try {
      TicketCaptureCadenceScheduler clock = new TicketCaptureCadenceScheduler(android.os.SystemClock.elapsedRealtime());
      long[] intervals = new long[40];
      long lastUs = 0L;
      for (int i = 0; i <= intervals.length; i++) {
        long now = android.os.SystemClock.elapsedRealtime();
        long wait = clock.waitMillis(now, true, true);
        if (wait > 0) android.os.SystemClock.sleep(wait);
        now = android.os.SystemClock.elapsedRealtime();
        boolean mediaEligible = clock.beginCapture(now, true, true);
        long startUs = android.os.SystemClock.elapsedRealtimeNanos() / 1_000L;
        clock.restartPeriodFrom((startUs + 999L) / 1_000L, mediaEligible);
        if (i > 0) intervals[i - 1] = startUs - lastUs;
        lastUs = startUs;
        boolean expectList = i % 2 == 0;
        TicketFrameSamples frame = new TicketFrameSamples(expectList ? list : empty, () -> {
          throw new AssertionError("active synthetic verification copied the full screen");
        }, crop, gpu, TicketFrameSamples.Probe.TICKET, false);
        String actual = TicketUserDisplayCaptureMain.classifyTicketActionVisualState(frame, false).state;
        require(actual.equals(expectList ? listState : "unknown"), "alternating pictures have distinct current decisions");
      }
      Arrays.sort(intervals);
      require(intervals[0] >= TicketCaptureCadenceScheduler.ACTIVE_INTERVAL_MILLIS * 1_000L, "active capture floor");
      System.out.println("SAMPLE_BENCH case=active_interval samples=40 wall_p50_us=" + intervals[19] +
        " wall_p95_us=" + intervals[37]);
    } finally { empty.recycle(); }
  }

  private static void checkSwatchCorners(int[] pixels, int width, int[] colors) {
    int top = width;
    int bottom = pixels.length - 2 * width;
    require(pixels[top + 1] == colors[0] && pixels[top + width - 2] == colors[1] &&
      pixels[bottom + 1] == colors[2] && pixels[bottom + width - 2] == colors[3],
      "GPU tiles preserve the crop and ARGB channel order");
  }

  private static void verifyNativeSubmitInput() throws Exception {
    Bitmap image=Bitmap.createBitmap(1080,2424,Bitmap.Config.ARGB_8888);
    android.graphics.Canvas canvas=new android.graphics.Canvas(image);
    android.graphics.Paint paint=new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
    paint.setTypeface(android.graphics.Typeface.create("sans-serif",android.graphics.Typeface.NORMAL));
    android.graphics.Rect crop=new android.graphics.Rect(4,200,1077,2421);
    try (TicketGpuFrameReadback gpu = new TicketGpuFrameReadback(crop)) {
      int[] coarseValuesByLength=new int[9],retainedUnprovedByLength=new int[9],recoveredByLength=new int[9];
      for(String digits:new String[]{"12","012","0123","01234","012345","0123456","01234567"}) {
        drawSubmitInput(canvas,paint,digits,44,0,false,true,crop);
        int[] coarse=TicketFrameSamples.softwarePixels(image,crop,96,144,false);
        Object result=classifyPopup(image,crop,gpu);
        String state=probeField(result,"state");
        TicketControlCodeVisualClassifier.SubmitLayout layout = new TicketControlCodeVisualClassifier.SubmitLayout(coarse);
        String original = layout.state;
        boolean gated=original.equals("control_popup_static_ready")&&layout.spanRejected;
        String diagnostic=" length="+digits.length()+" coarse="+original+" final="+state+" span_rejected="+gated;
        require(state.equals(original)||(gated&&state.equals("control_popup_value_ready")),"native input preserves the bounded admission contract"+diagnostic);
        require(probeField(result,"inputBounds").equals(layout.inputBounds)&&
          probeField(result,"submitBounds").equals(layout.buttonBounds),"native input preserves coarse targets"+diagnostic);
        if(original.equals("control_popup_value_ready"))coarseValuesByLength[digits.length()]++;
        else if(!gated)retainedUnprovedByLength[digits.length()]++;
        else if(state.equals("control_popup_value_ready"))recoveredByLength[digits.length()]++;
      }
      int gatedNumeric=0,recovered=0,placeholderChecks=0,caretChecks=0;
      for(int size=24;size<=60;size+=4)for(int phase=0;phase<16;phase++) {
        for(String text:new String[]{"01234567","Kontroles kods"}) {
          drawSubmitInput(canvas,paint,text,size,phase,false,true,crop);
          int[] coarse=TicketFrameSamples.softwarePixels(image,crop,96,144,false);
          TicketControlCodeVisualClassifier.SubmitLayout layout = new TicketControlCodeVisualClassifier.SubmitLayout(coarse);
          String original = layout.state;
          boolean gated=original.equals("control_popup_static_ready")&&layout.spanRejected;
          Object result=classifyPopup(image,crop,gpu);
          String state=probeField(result,"state");
          require(state.equals(original)||(gated&&state.equals("control_popup_value_ready")),"native matrix preserves original admission outside the gated fallback");
          require(probeField(result,"inputBounds").equals(layout.inputBounds)&&
            probeField(result,"submitBounds").equals(layout.buttonBounds),"native matrix preserves coarse targets");
          if(!gated)continue;
          if(text.equals("01234567")) {
            gatedNumeric++;
            if(state.equals("control_popup_value_ready")){recovered++;recoveredByLength[text.length()]++;}
            drawSubmitInput(canvas,paint,text,size,phase,true,true,crop);
            int[] withCaret=TicketFrameSamples.softwarePixels(image,crop,96,144,false);
            if(new TicketControlCodeVisualClassifier.SubmitLayout(withCaret).state.equals("control_popup_static_ready")&&
              new TicketControlCodeVisualClassifier.SubmitLayout(withCaret).spanRejected) {
              require(!probeField(classifyPopup(image,crop,gpu),"state").equals("control_popup_value_ready"),
                "ambiguous eight-digit input with caret stays conservative");
              caretChecks++;
            }
          } else {
            require(state.equals("control_popup_static_ready"),"native placeholder cannot bypass span rejection");
            placeholderChecks++;
          }
        }
      }
      int[] weights={300,100},gatedByWeight=new int[2],recoveredByWeight=new int[2];
      for(int weightIndex=0;weightIndex<weights.length;weightIndex++) {
        paint.setTypeface(android.graphics.Typeface.create(
          android.graphics.Typeface.create("sans-serif",android.graphics.Typeface.NORMAL),weights[weightIndex],false));
        require(paint.getTypeface().getWeight()==weights[weightIndex],"native fixture font weight");
        for(int ink:new int[]{0xff3c3c3c,0xff4b4b4b})for(int size:new int[]{56,60})
          for(int phaseX:new int[]{0,4,8})for(int phaseY=0;phaseY<16;phaseY++) {
            drawSubmitInput(canvas,paint,"01234567",size,phaseX,phaseY,false,true,crop,ink);
            int[] coarse=TicketFrameSamples.softwarePixels(image,crop,96,144,false);
            TicketControlCodeVisualClassifier.SubmitLayout layout = new TicketControlCodeVisualClassifier.SubmitLayout(coarse);
            String original = layout.state;
            boolean gated=original.equals("control_popup_static_ready")&&layout.spanRejected;
            Object result=classifyPopup(image,crop,gpu);
            String state=probeField(result,"state");
            require(state.equals(original)||(gated&&state.equals("control_popup_value_ready")),"native thin input preserves ungated admission");
            require(probeField(result,"inputBounds").equals(layout.inputBounds)&&
              probeField(result,"submitBounds").equals(layout.buttonBounds),"native thin input preserves coarse targets");
            if(!gated)continue;
            gatedNumeric++;gatedByWeight[weightIndex]++;
            if(state.equals("control_popup_value_ready")){recovered++;recoveredByLength[8]++;recoveredByWeight[weightIndex]++;}
            for(boolean caret:new boolean[]{false,true}) {
              drawSubmitInput(canvas,paint,caret?"01234567":"Kontroles kods",size,phaseX,phaseY,caret,true,crop,ink);
              int[] control=TicketFrameSamples.softwarePixels(image,crop,96,144,false);
              TicketControlCodeVisualClassifier.SubmitLayout controlLayout = new TicketControlCodeVisualClassifier.SubmitLayout(control);
              String controlOriginal = controlLayout.state;
              boolean controlGated=controlOriginal.equals("control_popup_static_ready")&&controlLayout.spanRejected;
              Object controlResult=classifyPopup(image,crop,gpu);
              String controlState=probeField(controlResult,"state");
              require(controlState.equals(controlOriginal),"same-style placeholder or caret cannot bypass admission");
              require(probeField(controlResult,"inputBounds").equals(controlLayout.inputBounds)&&
                probeField(controlResult,"submitBounds").equals(controlLayout.buttonBounds),"same-style negative controls preserve targets");
              if(controlGated){
                if(caret)caretChecks++;else placeholderChecks++;
              }
            }
          }
      }
      paint.setTypeface(android.graphics.Typeface.create("sans-serif",android.graphics.Typeface.NORMAL));
      require(gatedNumeric>0&&recovered==gatedNumeric&&placeholderChecks>0&&caretChecks>0,"native same-frame fallback and negative controls exercised gated_numeric="+
        gatedNumeric+" recovered="+recovered+" placeholders="+placeholderChecks+" carets="+caretChecks+
        " gated_by_weight="+Arrays.toString(gatedByWeight)+" recovered_by_weight="+Arrays.toString(recoveredByWeight));
      drawSubmitInput(canvas,paint,"",44,0,true,true,crop);
      require(!probeField(classifyPopup(image,crop,gpu),"state").equals("control_popup_value_ready"),"caret alone is not a value");
      drawSubmitInput(canvas,paint,"01234567",44,0,false,false,crop);
      require(!probeField(classifyPopup(image,crop,gpu),"state").equals("control_popup_value_ready"),"native digits cannot invent a submit control");
      System.err.println("NATIVE_INPUT_OK lengths=2..8 coarse_values="+Arrays.toString(Arrays.copyOfRange(coarseValuesByLength,2,9))+
        " retained_unproved="+Arrays.toString(Arrays.copyOfRange(retainedUnprovedByLength,2,9))+
        " recovered="+Arrays.toString(Arrays.copyOfRange(recoveredByLength,2,9))+" gated_numeric="+gatedNumeric+
        " placeholder_checks="+placeholderChecks+" caret_checks="+caretChecks+
        " weights="+Arrays.toString(weights)+" gated_by_weight="+Arrays.toString(gatedByWeight)+
        " recovered_by_weight="+Arrays.toString(recoveredByWeight));
    } finally { image.recycle(); }
  }

  private static TicketUserDisplayCaptureMain.VisualProbeClassification classifyPopup(Bitmap bitmap, Rect crop, TicketGpuFrameReadback gpu) {
    TicketFrameSamples frame = new TicketFrameSamples(bitmap, () -> bitmap, crop, gpu, TicketFrameSamples.Probe.POPUP, false);
    return TicketUserDisplayCaptureMain.classifyControlCodeVisualState(frame, false, true);
  }

  private static String probeField(Object value,String name) throws Exception {
    java.lang.reflect.Field field=value.getClass().getDeclaredField(name);field.setAccessible(true);
    return (String)field.get(value);
  }

  private static void drawSubmitInput(android.graphics.Canvas canvas,android.graphics.Paint paint,String text,
    int size,int phase,boolean caret,boolean button,android.graphics.Rect crop) {
    drawSubmitInput(canvas,paint,text,size,phase,phase,caret,button,crop,0xff202020);
  }

  private static void drawSubmitInput(android.graphics.Canvas canvas,android.graphics.Paint paint,String text,
    int size,int phaseX,int phaseY,boolean caret,boolean button,android.graphics.Rect crop,int ink) {
    float scaleX=crop.width()/96f,scaleY=crop.height()/144f;
    canvas.drawColor(0xff303030);paint.setColor(0xffeeeeee);
    canvas.drawRect(crop.left+16*scaleX,crop.top+60*scaleY,crop.left+80*scaleX,crop.top+90*scaleY,paint);
    if(button){paint.setColor(0xffffa000);canvas.drawRect(crop.left+62*scaleX,crop.top+73*scaleY,crop.left+84*scaleX,crop.top+82*scaleY,paint);}
    paint.setColor(ink);paint.setTextSize(size);
    float left=crop.left+32*scaleX+phaseX,baseline=crop.top+70*scaleY+phaseY;
    canvas.drawText(text,left,baseline,paint);
    if(caret){float x=left+paint.measureText(text)+4;canvas.drawRect(x,baseline-size,x+2,baseline,paint);}
  }

  private static void verifySharedReadback() throws Exception {
    Class<?> owner=Class.forName(TicketUserDisplayCaptureMain.class.getName()+"$CapturedFrame");
    Constructor<?> constructor=owner.getDeclaredConstructor(Bitmap.class,Object.class,HardwareBuffer.class);
    constructor.setAccessible(true);
    Method read=owner.getDeclaredMethod("readableBitmap"),release=owner.getDeclaredMethod("releaseReadableBitmap"),
      diagnostic=owner.getDeclaredMethod("workDiagnostic"),
      retain=owner.getDeclaredMethod("retain"),close=owner.getDeclaredMethod("close");
    for(Method method:new Method[]{read,release,diagnostic,retain,close})method.setAccessible(true);
    for(boolean hardware:new boolean[]{false,true}) {
      Bitmap original=syntheticBitmap(hardware);
      Object frame=constructor.newInstance(original,null,null);
      boolean readerOpen=true,encoderOpen=false;
      try {
        retain.invoke(frame);encoderOpen=true;
        Bitmap readable=(Bitmap)read.invoke(frame);
        String firstReadback=(String)diagnostic.invoke(frame);
        require(readable==read.invoke(frame),"one readable bitmap per capture");
        require(firstReadback.equals(diagnostic.invoke(frame)),"cached readers retain first readback timing");
        long readbackUs=Long.parseLong(firstReadback.split(" readback_us=")[1].split(" ")[0]);
        require(hardware?readbackUs>0:readbackUs==0,"only real hardware readback reports copy work");
        require((readable!=original)==hardware,"copy only hardware captures");
        require(readable.getConfig()==Bitmap.Config.ARGB_8888,"software readback format");
        release.invoke(frame);release.invoke(frame);
        require(firstReadback.equals(diagnostic.invoke(frame)),"readback timing survives software release");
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
