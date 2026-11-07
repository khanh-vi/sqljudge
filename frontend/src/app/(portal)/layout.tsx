import { Navbar } from '@/components/portal/Navbar';

export default function PortalLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <div className="min-h-screen flex flex-col bg-zinc-50 dark:bg-zinc-950">
      <Navbar />
      <main className="flex-1 max-w-7xl w-full mx-auto px-4 sm:px-6 lg:px-8 py-6">
        {children}
      </main>
      <footer className="border-t border-zinc-200 dark:border-zinc-800/80 bg-white dark:bg-zinc-950 py-6 text-center text-xs text-zinc-500">
        <div className="max-w-7xl mx-auto px-4 flex flex-col sm:flex-row items-center justify-between gap-4">
          <p>© 2026 SQL Judge Platform. Built for University Database Systems.</p>
          <div className="flex items-center gap-3 font-mono text-[11px]">
            <span>Engine: Fulgor Rust Core (v0.1.0)</span>
            <span>•</span>
            <span>Dialects: MSSQL, Postgres, MySQL, SQLite</span>
          </div>
        </div>
      </footer>
    </div>
  );
}
