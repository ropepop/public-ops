#!/usr/bin/env python3
"""Check publication, restart and anonymous access on a disposable populated database."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
from runtime_journey import Browser, command, module_bundle, port, wait

ROOT = Path(__file__).resolve().parent
WORKLOAD = ROOT.parent


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--bundle', required=True)
    options = parser.parse_args()
    bundle = module_bundle(['--bundle', options.bundle])
    children = []
    logs = []
    with tempfile.TemporaryDirectory(prefix='train-schema-journey-') as temporary:
        directory = Path(temporary)

        def launch(args, name):
            log = (directory / (name + '.log')).open('w+')
            logs.append(log)
            child = subprocess.Popen(args, stdout=log, stderr=log)
            children.append(child)
            return child

        try:
            cli_home=directory/'cli-home';cli_home.mkdir(mode=0o700)
            cli_config=cli_home/'cli.toml'
            cli_config.touch(mode=0o600)
            db_port = port()
            database = f'http://127.0.0.1:{db_port}'
            db=launch(['spacetime','--config-path',str(cli_config),'start','--listen-addr',f'127.0.0.1:{db_port}','--data-dir',str(directory/'database'),'--jwt-pub-key-path',str(directory/'id_ecdsa.pub'),'--jwt-priv-key-path',str(directory/'id_ecdsa'),'--page_pool_max_size','134217728','--non-interactive'],name='database')
            wait(lambda:Browser(db_port).request('/v1/ping')[0]==200 and db.poll() is None)
            model=json.loads(command(['node',str(ROOT/'support/schema_model.cjs'),str(WORKLOAD/'spacetimedb')]))
            objects={item['key']:item for item in model['objects']}
            def schema_value(kind,key):
                for suffix in ('.primaryKey()','.index()','.autoInc()'):kind=kind.replace(suffix,'')
                kind=kind.split('.default(')[0]
                scalar={'t.string()':json.dumps('fixture:'+key+' Rīga 😀'),'t.bool()':'true','t.number()':'56.950123456789','t.u32()':'4294967295','t.u64()':'123456789012345n','t.scheduleAt()':'ScheduleAt.time(BigInt(Date.now()+86400000)*1000n)'}
                if kind in scalar:return scalar[kind]
                if kind.startswith('t.array('):return '['+schema_value(kind[8:-1],key)+']'
                if kind.startswith('t.option('):return schema_value(kind[9:-1],key)
                return '{'+','.join(field['name']+':'+schema_value(field['type'],key+field['name']) for field in objects[kind]['fields'])+'}'
            schema_module=directory/'schema-module';(schema_module/'src').mkdir(parents=True)
            for name in ('package.json','package-lock.json','tsconfig.json'):shutil.copy2(WORKLOAD/'spacetimedb'/name,schema_module/name)
            (schema_module/'node_modules').symlink_to(WORKLOAD/'spacetimedb/node_modules',target_is_directory=True)
            seed='\n'.join('ctx.db.'+table['name']+'.insert({'+','.join(field['name']+':'+schema_value(field['type'],table['name']+field['name']) for field in table['fields'])+'});' for table in model['tables'])
            (schema_module/'src/index.ts').write_text((WORKLOAD/'spacetimedb/src/index.ts').read_text()+'\nexport const fixtureSchemaSeed=spacetimedb.reducer({name:"fixture_schema_seed"},ctx=>{\n'+seed+'\n});\n')
            schema_db='train-schema-fixture'
            schema_args=['spacetime','--config-path',str(cli_config)]
            publish_args=['publish','--server',database,'--no-config','--yes','--delete-data=never']
            command(schema_args+publish_args+['--module-path',str(schema_module),schema_db],cwd=directory)
            command(schema_args+['call','--server',database,'--no-config',schema_db,'fixture_schema_seed'],cwd=directory)
            def schema_rows():
                return {table['name']:command(schema_args+['sql','--server',database,'--no-config',schema_db,'SELECT * FROM '+table['name']],cwd=directory) for table in model['tables']}
            before_schema=schema_rows()
            assert before_schema and all(b'fixture:' in row for row in before_schema.values()), 'missing synthetic row'
            command(schema_args+publish_args+['--js-path',str(bundle),schema_db],cwd=directory)
            assert before_schema == schema_rows(), 'canonical publication changed stored rows'
            public_tables={'trainbot_runtime_state','trainbot_station','trainbot_trip_stop','trainbot_trip_live','trainbot_trip_timeline_bucket','trainbot_public_sighting','trainbot_incident_summary','trainbot_incident_event','trainbot_incident_comment','trainbot_service_station','trainbot_trip_public'}
            for table in model['tables']:
                result=subprocess.run(schema_args+['sql','--server',database,'--no-config','--anonymous',schema_db,'SELECT * FROM '+table['name']],cwd=directory,capture_output=True,timeout=20)
                assert (result.returncode == 0) == (table['name'] in public_tables), table['name']
            db.terminate();db.wait(8)
            db=launch(['spacetime','--config-path',str(cli_config),'start','--listen-addr',f'127.0.0.1:{db_port}','--data-dir',str(directory/'database'),'--jwt-pub-key-path',str(directory/'id_ecdsa.pub'),'--jwt-priv-key-path',str(directory/'id_ecdsa'),'--page_pool_max_size','134217728','--non-interactive'],name='database-restart')
            wait(lambda:Browser(db_port).request('/v1/ping')[0]==200 and db.poll() is None)
            assert before_schema == schema_rows(), 'database restart changed stored rows'
        finally:
            for child in reversed(children):
                if child.poll() is None:
                    child.terminate()
                    try:
                        child.wait(7)
                    except subprocess.TimeoutExpired:
                        child.kill()
                        child.wait()
            for log in logs:
                log.close()
    print('PASS canonical publication, anonymous table boundaries and persistence after database restart')


if __name__ == '__main__':
    main()
