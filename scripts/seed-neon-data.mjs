import { Client } from '@neondatabase/serverless';
import fs from 'node:fs';

const envFile = fs.readFileSync('.env.local', 'utf8');
const envVars = Object.fromEntries(
  envFile
    .split('\n')
    .filter((line) => line.trim() && !line.startsWith('#'))
    .map((line) => {
      const idx = line.indexOf('=');
      const key = line.slice(0, idx).trim();
      let val = line.slice(idx + 1).trim();
      if (val.startsWith('"') && val.endsWith('"')) val = val.slice(1, -1);
      return [key, val];
    })
);

const connectionString = envVars.DATABASE_URL;
const client = new Client(connectionString);
await client.connect();

try {
  const userCount = await client.query('SELECT count(*) as count FROM users');
  console.log(`Current user count in Neon: ${userCount.rows[0].count}`);

  if (parseInt(userCount.rows[0].count) === 0) {
    console.log('Seeding initial data into Neon...');
    await client.query(`
      INSERT INTO users (username, email, full_name, organization, password_hash, role, rating, max_rating, solved_count)
      VALUES 
      ('admin', 'admin@sqljudge.uit.edu.vn', 'Super Administrator', 'University of Information Technology (UIT)', '$argon2id$v=19$m=19456,t=2,p=1$fakeadminhash$fake', 'admin', 2400, 2400, 50),
      ('instructor_khanhvi', 'khanhvi@uit.edu.vn', 'Dr. Khanh Vi', 'University of Information Technology (UIT)', '$argon2id$v=19$m=19456,t=2,p=1$fakeinstructorhash$fake', 'subadmin', 2100, 2100, 40),
      ('student_baryuh', 'baryuh@student.uit.edu.vn', 'Nguyen Gia Huy', 'University of Information Technology (UIT)', '$argon2id$v=19$m=19456,t=2,p=1$fakestudenthash$fake', 'member', 1650, 1680, 15);
    `);
    console.log('✅ Seeded users into Neon!');
  }

  const contestCount = await client.query('SELECT count(*) as count FROM contests');
  console.log(`Current contest count in Neon: ${contestCount.rows[0].count}`);
  if (parseInt(contestCount.rows[0].count) === 0) {
    const adminIdRes = await client.query("SELECT id FROM users WHERE username = 'instructor_khanhvi'");
    const instructorId = adminIdRes.rows[0]?.id || 1;

    await client.query(`
      INSERT INTO contests (slug, title, description_md, rule_type, allowed_dialects, start_time, end_time, freeze_time, penalty_minutes, is_published, created_by)
      VALUES (
        'fulgor-national-sql-cup-2026',
        'Fulgor National SQL Grand Prix 2026',
        'University SQL Competition powered by Fulgor Engine and Neon Postgres',
        'icpc',
        '{mssql,postgres,mysql,sqlite}',
        NOW() - INTERVAL '2 hours',
        NOW() + INTERVAL '1 hour',
        NOW() - INTERVAL '15 minutes',
        20,
        true,
        $1
      );
    `, [instructorId]);
    console.log('✅ Seeded contest into Neon!');
  }
} finally {
  await client.end();
}
