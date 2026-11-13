import { NextResponse } from 'next/server';
import { checkNeonHealth } from '@/lib/neon';

export const dynamic = 'force-dynamic';

export async function GET() {
  try {
    const health = await checkNeonHealth();
    return NextResponse.json({
      success: true,
      service: 'neon-postgres',
      timestamp: new Date().toISOString(),
      health,
    });
  } catch (error) {
    return NextResponse.json(
      {
        success: false,
        service: 'neon-postgres',
        error: error instanceof Error ? error.message : String(error),
      },
      { status: 500 }
    );
  }
}
