import sys, subprocess, json
sys.path.insert(0, 'bench')
import bench

app = sys.argv[1]
def sql(q):
    pw = subprocess.run(["sudo","-n","docker","exec","bench-mysql","printenv","MYSQL_ROOT_PASSWORD"],capture_output=True,text=True).stdout.strip()
    return subprocess.run(["sudo","-n","docker","exec","-i","bench-mysql","mysql","-uroot",f"-p{pw}","-N","-e",q],capture_output=True,text=True).stdout

for other in ("php","rust"):
    for role in ("app","queue","scheduler"):
        bench.docker("rm", "-f", bench.container(other, role), check=False)
bench.compose(None, "up", "-d", "mysql", "mailpit")
bench.restore_db()
bench.start_app(app, recreate=True)
s = bench.Session(); s.login()
path = f"/{bench.TEAM}/campaigns/{bench.CAMPAIGN_ID}"
status, body = s.get(path)                      # warm, and read the Inertia version
inertia = {"X-Inertia": "true", "X-Inertia-Version": s.version} if s.version else {"X-Inertia": "true"}
sql("SET GLOBAL log_output='TABLE'; SET GLOBAL general_log=OFF; TRUNCATE mysql.general_log; SET GLOBAL general_log=ON;")
status, body = s.get(path, inertia)
sql("SET GLOBAL general_log=OFF;")
print(f"== {app} status={status} bytes={len(body)}")
print("total statements:", sql("SELECT COUNT(*) FROM mysql.general_log WHERE command_type IN ('Query','Execute')").strip())
print(sql("SELECT COUNT(*) c, LEFT(REGEXP_REPLACE(CONVERT(argument USING utf8mb4), '[0-9]+', 'N'), 140) q FROM mysql.general_log WHERE command_type IN ('Query','Execute') GROUP BY q ORDER BY c DESC LIMIT 45"))
