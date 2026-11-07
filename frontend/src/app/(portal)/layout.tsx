import { Navbar } from '@/components/portal/Navbar';

export default function PortalLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <div className="min-h-screen flex flex-col bg-[#09090b] text-zinc-100">
      <Navbar />
      <main className="flex-1 max-w-7xl w-full mx-auto px-4 sm:px-6 lg:px-8 py-6">
        {children}
      </main>
      <footer className="border-t border-white/[0.07] bg-[#09090b] py-6 text-center text-xs text-zinc-500 font-mono">
        <div className="max-w-7xl mx-auto px-4 flex flex-col sm:flex-row items-center justify-between gap-4">
          <p>© 2026 SQL Judge Platform. University Database Online Judge.</p>
          <div className="flex items-center gap-3 font-mono text-[11px] text-zinc-400">
            <span className="text-amber-400 font-bold">Fulgor Compiler Engine (v0.1.0)</span>
            <span>•</span>
            <span>T-SQL, PostgreSQL, MySQL, SQLite</span>
          </div>
        </div>
      </footer>
    </div>
  );
}
