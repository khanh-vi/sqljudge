import { Navbar } from '@/components/portal/Navbar';

export default function PortalLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <div className="min-h-screen flex flex-col justify-between bg-slate-50 dark:bg-zinc-950 text-slate-900 dark:text-zinc-100 bg-[radial-gradient(ellipse_80%_80%_at_50%_-20%,rgba(0,91,170,0.06),rgba(255,255,255,0))] dark:bg-[radial-gradient(ellipse_80%_80%_at_50%_-20%,rgba(120,119,198,0.12),rgba(255,255,255,0))] antialiased transition-colors">
      <Navbar />
      <main className="w-full max-w-[1600px] mx-auto px-4 sm:px-6 lg:px-10 py-8 flex-1">
        {children}
      </main>
      <footer className="border-t border-slate-200 dark:border-white/[0.07] bg-white/80 dark:bg-zinc-950/80 backdrop-blur-sm py-6 text-center text-xs text-slate-500 dark:text-zinc-500 font-mono transition-colors">
        <div className="w-full max-w-[1600px] mx-auto px-4 sm:px-6 lg:px-10 flex flex-col sm:flex-row items-center justify-between gap-4">
          <p>© 2026 SQL Judge Platform. University Database Online Judge.</p>
          <div className="flex items-center gap-3 font-mono text-[11px] text-slate-600 dark:text-zinc-400">
            <span className="text-[#005baa] dark:text-amber-400 font-medium">Fulgor Engine v1.0</span>
            <span>•</span>
            <span>T-SQL, PostgreSQL, MySQL, SQLite</span>
          </div>
        </div>
      </footer>
    </div>
  );
}
