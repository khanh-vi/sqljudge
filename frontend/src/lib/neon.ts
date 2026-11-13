import { neon, Pool } from '@neondatabase/serverless';

/**
 * Returns the pooled database connection string from environment variables.
 * In Next.js / Vercel, pooled connections (-pooler) are recommended for normal query traffic.
 */
export function getDatabaseUrl(): string {
  const url = process.env.DATABASE_URL;
  if (!url) {
    throw new Error('DATABASE_URL environment variable is not defined.');
  }
  return url;
}

/**
 * Executes a one-shot query over Neon HTTP transport.
 * Best for serverless function invocations with zero connection setup overhead.
 */
export function getNeonSql() {
  const url = getDatabaseUrl();
  return neon(url);
}

/**
 * Creates a connection pool for transaction support and batch operations.
 */
export function getNeonPool(): Pool {
  const url = getDatabaseUrl();
  return new Pool({ connectionString: url });
}

export interface NeonHealthCheckResult {
  status: 'healthy' | 'unhealthy';
  database: string;
  version: string;
  branch: string;
  branchId: string;
  userCount: number;
  contestCount: number;
  tables: string[];
}

/**
 * Performs a live health check query against Neon Lakebase Postgres.
 */
export async function checkNeonHealth(): Promise<NeonHealthCheckResult> {
  const sql = getNeonSql();

  const [dbMeta] = await sql`
    SELECT current_database() as database, version() as version;
  `;

  const [usersRes] = await sql`SELECT count(*)::int as count FROM users;`;
  const [contestsRes] = await sql`SELECT count(*)::int as count FROM contests;`;

  const tablesRes = await sql`
    SELECT table_name 
    FROM information_schema.tables 
    WHERE table_schema = 'public' 
    ORDER BY table_name ASC;
  `;

  return {
    status: 'healthy',
    database: String(dbMeta.database),
    version: String(dbMeta.version),
    branch: process.env.NEON_BRANCH || 'production',
    branchId: process.env.NEON_BRANCH_ID || 'unknown',
    userCount: Number(usersRes.count),
    contestCount: Number(contestsRes.count),
    tables: tablesRes.map((r) => String(r.table_name)),
  };
}
