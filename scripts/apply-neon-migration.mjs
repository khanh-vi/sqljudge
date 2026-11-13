import fs from 'node:fs';
import path from 'node:path';
import { Client } from '@neondatabase/serverless';

// 1. Read env variables from .env.local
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

// Use unpooled direct connection for migrations as per Neon guidelines
const connectionString = envVars.DATABASE_URL_UNPOOLED || envVars.DATABASE_URL;
if (!connectionString) {
  console.error('❌ Missing DATABASE_URL_UNPOOLED in .env.local');
  process.exit(1);
}

console.log('🔗 Connecting to Neon Postgres (unpooled endpoint) via Client...');
const client = new Client(connectionString);
await client.connect();

// 2. Read migration file
const migrationPath = path.join('migrations', '0001_sqljudge_genesis.sql');
const migrationSql = fs.readFileSync(migrationPath, 'utf8');

console.log(`📄 Applying ${migrationPath}...`);
try {
  await client.query(migrationSql);
  console.log('✅ Migration executed successfully!');
} catch (err) {
  console.error('Migration error:', err);
  process.exit(1);
} finally {
  await client.end();
}
