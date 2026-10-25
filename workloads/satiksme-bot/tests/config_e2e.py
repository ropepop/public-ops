#!/usr/bin/env python3
"""Current public/private configuration and private-file admission, synthetic inputs only."""
import json, os, struct, subprocess, sys, tempfile
from pathlib import Path
from build_probes import build

def main():
 native=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else build('config')
 base={'BOT_TOKEN':'123:synthetic','SATIKSME_WEB_PUBLIC_BASE_URL':'https://map.example/base/','SATIKSME_WEB_SESSION_SECRET_FILE':'/unused/session','SATIKSME_WEB_TELEGRAM_BOT_USERNAME':'@fixture'}
 private={'SATIKSME_WEB_ENABLED':'false','SATIKSME_CHAT_ANALYZER_ENABLED':'true','SATIKSME_CHAT_ANALYZER_API_ID':'123456','SATIKSME_CHAT_ANALYZER_API_HASH':'synthetic-hash','SATIKSME_CHAT_ANALYZER_CHAT_ID':'channel:55:999','SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY':'synthetic-key','SATIKSME_RUNTIME_SPACETIME_ENABLED':'true','SATIKSME_RUNTIME_SPACETIME_HOST':'https://db.invalid','SATIKSME_RUNTIME_SPACETIME_DATABASE':'synthetic','SATIKSME_RUNTIME_SPACETIME_JWT_PRIVATE_KEY_FILE':'/unused/key','SATIKSME_RUNTIME_SPACETIME_OIDC_AUDIENCE':'fixture'}
 count=0
 def check(changes=None,expected=None,error=None,worker=False):
  nonlocal count
  result=subprocess.run([str(native),*(['--analyzer'] if worker else [])],env=base|(private if worker else {})|(changes or {}),capture_output=True,timeout=5,check=True)
  assert not result.stderr,result.stderr
  value=json.loads(result.stdout);count+=1
  if error is not None:
   assert error in value.get('error',''),(changes,value,error)
   assert 'synthetic-key' not in value['error'] and 'synthetic-hash' not in value['error']
  else:
   assert 'error' not in value,(changes,value)
   for field,wanted in (expected or {}).items():assert value['config'][field]==wanted,(changes,field,value['config'][field],wanted)
  return value
 check(expected={'BotToken':'123:synthetic','SatiksmeWebPublicBaseURL':'https://map.example/base','SatiksmeWebTelegramBotUsername':'fixture','SatiksmeWebSSOEnabled':False,'HTTPTimeoutSec':40,'LongPollTimeout':30,'CatalogRefreshHours':24,'SatiksmeLiveViewerWindowSec':75,'SatiksmeLiveViewerGraceSec':10,'SatiksmeChatAnalyzerDryRun':True})
 for key in ('BOT_TOKEN','SATIKSME_WEB_PUBLIC_BASE_URL','SATIKSME_WEB_SESSION_SECRET_FILE','SATIKSME_WEB_TELEGRAM_BOT_USERNAME'):
  for value in ('',' ','\t'):check({key:value},error=key)
 for key,field in [('SATIKSME_WEB_ENABLED','SatiksmeWebEnabled'),('SATIKSME_WEB_SSO_ENABLED','SatiksmeWebSSOEnabled'),('SATIKSME_WEB_LIVE_VIEWER_HEARTBEAT_ENABLED','SatiksmeWebLiveViewerHeartbeatEnabled')]:
  for value,wanted in [('1',True),(' TRUE ',True),('yes',True),('on',True),('0',False),('false',False),('NO',False),('off',False)]:check({key:value},expected={field:wanted})
  for value in ('bad','t',' '):check({key:value},error=key)
 for key in ('LONG_POLL_TIMEOUT','HTTP_TIMEOUT_SEC','SATIKSME_WEB_PORT','SATIKSME_CATALOG_REFRESH_HOURS'):
  for value in ('31.0','invalid',' 31','9223372036854775808'):check({key:value},error=key)
 for value in ('0','65536','-1'):check({'SATIKSME_WEB_PORT':value},error='SATIKSME_WEB_PORT')
 check({'SATIKSME_WEB_PORT':'65535'},expected={'SatiksmeWebPort':65535})
 check({'LONG_POLL_TIMEOUT':'-1','HTTP_TIMEOUT_SEC':'1'},expected={'LongPollTimeout':-1,'HTTPTimeoutSec':1})
 for key,field,default in [('SATIKSME_CATALOG_REFRESH_HOURS','CatalogRefreshHours',24),('SATIKSME_CLEANUP_INTERVAL_MINUTES','CleanupIntervalMinutes',10),('SATIKSME_LIVE_VIEWER_WINDOW_SEC','SatiksmeLiveViewerWindowSec',75),('SATIKSME_LIVE_VIEWER_GRACE_SEC','SatiksmeLiveViewerGraceSec',10)]:
  check({key:'0'},expected={field:default});check({key:'7'},expected={field:7})
 check({'SATIKSME_LIVE_TRANSPORT_POLL_BASE_SEC':'20','SATIKSME_LIVE_TRANSPORT_POLL_MAX_UNCHANGED_SEC':'1'},expected={'SatiksmeLiveTransportPollMaxUnchangedSec':20})
 for value in ('UTC','Europe/Riga','Asia/Kathmandu'):check({'TZ':value},expected={'Timezone':value})
 check({'TZ':'Mars/Nowhere'},error='invalid TZ')
 check({'SATIKSME_CATALOG_OUTPUT_PATH':'a/../file.json'},expected={'CatalogOutputPath':'file.json'})
 check(worker=True,expected={'SatiksmeWebEnabled':False,'SatiksmeRuntimeSpacetimeEnabled':True,'SatiksmeChatAnalyzerEnabled':True})
 for key in ('SATIKSME_WEB_ENABLED','SATIKSME_CHAT_ANALYZER_ENABLED'):
  check({key:'true' if key=='SATIKSME_WEB_ENABLED' else 'false'},worker=True,error='private analyzer requires')
 check({'SATIKSME_RUNTIME_SPACETIME_ENABLED':'false'},worker=True,error='private analyzer requires')
 for suffix in ('HOST','DATABASE','JWT_PRIVATE_KEY_FILE'):
  check({'SATIKSME_RUNTIME_SPACETIME_'+suffix:' '},worker=True,error='SATIKSME_RUNTIME_SPACETIME_'+suffix)
 check({'SATIKSME_RUNTIME_SPACETIME_OIDC_AUDIENCE':' '},worker=True,expected={'SatiksmeRuntimeSpacetimeOIDCAudience':'satiksme-bot-web'})
 check({'SATIKSME_RUNTIME_SPACETIME_OIDC_AUDIENCE':' ','SATIKSME_WEB_SPACETIME_OIDC_AUDIENCE':' '},worker=True,error='SATIKSME_RUNTIME_SPACETIME_OIDC_AUDIENCE')
 for ttl in ('0','86401'):check({'SATIKSME_RUNTIME_SPACETIME_TOKEN_TTL_SEC':ttl},worker=True,error='SATIKSME_RUNTIME_SPACETIME_TOKEN_TTL_SEC')
 for ttl in (1,86400):check({'SATIKSME_RUNTIME_SPACETIME_TOKEN_TTL_SEC':str(ttl)},worker=True,expected={'SatiksmeRuntimeSpacetimeTokenTTLSec':ttl})
 for suffix in ('API_ID','API_HASH','CHAT_ID','SESSION_FILE'):check({'SATIKSME_CHAT_ANALYZER_'+suffix:' '},worker=True,error='SATIKSME_CHAT_ANALYZER_'+suffix)
 for suffix,field,fallback in [('BATCH_LIMIT','SatiksmeChatAnalyzerBatchLimit',5),('COLLECTION_PAGE_SIZE','SatiksmeChatAnalyzerCollectionPageSize',25)]:
  for raw in ('0','-1'):check({'SATIKSME_CHAT_ANALYZER_'+suffix:raw},worker=True,expected={field:fallback})
  check({'SATIKSME_CHAT_ANALYZER_'+suffix:'bad'},worker=True,error=suffix)
 for suffix,field in [('POLL_INTERVAL','SatiksmeChatAnalyzerPollInterval'),('MAX_MESSAGE_AGE','SatiksmeChatAnalyzerMaxMessageAge'),('MODEL_TIMEOUT','SatiksmeChatAnalyzerModelTimeout'),('RETRY_BASE_DELAY','SatiksmeChatAnalyzerRetryBaseDelay'),('RETRY_MAX_DELAY','SatiksmeChatAnalyzerRetryMaxDelay')]:
  for raw,wanted in [('1ns',1),('.5s',500_000_000),('1h2m3.456789012s',3_723_456_789_012)]:
   extra={'SATIKSME_CHAT_ANALYZER_RETRY_BASE_DELAY':'1ns'} if suffix=='RETRY_MAX_DELAY' else {}
   check(extra|{'SATIKSME_CHAT_ANALYZER_'+suffix:raw},worker=True,expected={field:wanted})
  for raw in ('0','-1s','1d','1e3','9223372036854775808ns'):check({'SATIKSME_CHAT_ANALYZER_'+suffix:raw},worker=True,error=suffix)
 check({'SATIKSME_CHAT_ANALYZER_MODEL_CALL_DELAY':'0'},worker=True,expected={'SatiksmeChatAnalyzerModelCallDelay':0})
 check({'SATIKSME_CHAT_ANALYZER_MODEL_CALL_DELAY':'-1ns'},worker=True,error='MODEL_CALL_DELAY')
 check({'SATIKSME_CHAT_ANALYZER_PROCESS_INTERVAL':'4m59s'},worker=True,error='at least 5m')
 check({'SATIKSME_CHAT_ANALYZER_PROCESS_START':'23:59','SATIKSME_CHAT_ANALYZER_PROCESS_END':'08:00'},worker=True,expected={'SatiksmeChatAnalyzerProcessStartMinute':1439,'SatiksmeChatAnalyzerProcessEndMinute':480})
 for raw in ('24:00','00:60','now'):check({'SATIKSME_CHAT_ANALYZER_PROCESS_START':raw},worker=True,error='PROCESS_START')
 check({'SATIKSME_CHAT_ANALYZER_PROCESS_START':'20:00'},worker=True,error='must differ')
 for raw,wanted in [('0.82',.82),('0x1.ap-1',.8125),('1',1.0),('1e-5',.00001)]:
  got=check({'SATIKSME_CHAT_ANALYZER_MIN_CONFIDENCE':raw},worker=True);assert got['confidence']==struct.pack('>d',wanted).hex(),(raw,got)
 for raw in ('0','-0.1','1.1','invalid','Infinity'):check({'SATIKSME_CHAT_ANALYZER_MIN_CONFIDENCE':raw},worker=True,error='MIN_CONFIDENCE')
 for provider in ('openai','openrouter','ollama'):check({'SATIKSME_CHAT_ANALYZER_MODEL_PROVIDER':provider},worker=True,expected={'SatiksmeChatAnalyzerModelProvider':provider,'SatiksmeChatAnalyzerGoogleModelAuto':False})
 check({'SATIKSME_CHAT_ANALYZER_MODEL_PROVIDER':'invalid'},worker=True,error='MODEL_PROVIDER')
 check({'SATIKSME_CHAT_ANALYZER_MODEL_BASE_URL':'http://satiksme_qwen:11434/v1/','SATIKSME_CHAT_ANALYZER_MODEL_NAME':'qwen-old'},worker=True,expected={'SatiksmeChatAnalyzerModelBaseURL':'https://generativelanguage.googleapis.com/v1beta/openai','SatiksmeChatAnalyzerModelName':'auto','SatiksmeChatAnalyzerGoogleModelAuto':True})
 with tempfile.TemporaryDirectory(prefix='satiksme-config-') as raw:
  directory=Path(raw);key=directory/'key';key.write_text(' synthetic-key ');key.chmod(0o600)
  settings={'SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY':'','SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY_FILE':str(key)}
  check(settings,worker=True,expected={'SatiksmeChatAnalyzerModelAPIKey':'synthetic-key'})
  key.chmod(0o400);check(settings,worker=True,expected={'SatiksmeChatAnalyzerModelAPIKey':'synthetic-key'})
  for mode in (0o640,0o644):key.chmod(mode);check(settings,worker=True,error='GOOGLE_API_KEY')
  key.chmod(0o600);link=directory/'link';link.symlink_to(key)
  for path in (link,directory/'missing',directory):check(settings|{'SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY_FILE':str(path)},worker=True,error='GOOGLE_API_KEY')
  check(settings|{'SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY':'synthetic-key','SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY_FILE':str(directory/'missing')},worker=True)
 print(f'PASS {count} current public/private configuration and private-file admission contracts')
if __name__=='__main__':main()
