import { Footer, Topbar } from '@/components/Topbar';

export default function PortalLayout({ children }: { children: React.ReactNode }) {
  return (
    <>
      <Topbar />
      <main>{children}</main>
      <Footer />
    </>
  );
}
