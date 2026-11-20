-- MySQL sandbox security hardening & grant permissions for dynamic sj_% databases
GRANT ALL PRIVILEGES ON `sj\_%`.* TO 'sqljudge_sandbox'@'%';
FLUSH PRIVILEGES;
