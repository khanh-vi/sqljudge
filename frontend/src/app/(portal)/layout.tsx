import { Navbar } from '@/components/portal/Navbar';

export default function PortalLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <div className="min-h-screen flex flex-col justify-between bg-zinc-950 text-zinc-100 bg-[radial-gradient(ellipse_80%_80%_at_50%_-20%,rgba(120,119,198,0.12),rgba(255,255,255,0))] antialiased">
      <Navbar />
      <main className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 w-full py-8 flex-1">
        {children}
      </main>
      <footer className="border-t border-white/[0.07] bg-zinc-950/80 backdrop-blur-sm py-6 text-center text-xs text-zinc-500 font-mono">
        <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 flex flex-col sm:flex-row items-center justify-between gap-4">
          <p>© 2026 SQL Judge Platform. University Database Online Judge.</p>
          <div className="flex items-center gap-3 font-mono text-[11px] text-zinc-400">
            <span className="text-amber-400 font-medium">Fulgor Engine v1.0</span>
            <span>•</span>
            <span>T-SQL, PostgreSQL, MySQL, SQLite</span>
          </div>
        </div>
      </footer>
    </div>
  );
}
