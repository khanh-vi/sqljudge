import { redirect } from 'next/navigation';

// Đường dẫn cũ /workspace/<đề> chuyển sang /problems/<đề> (giống giao diện cũ).
export default async function WorkspaceRedirect({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = await params;
  redirect(`/problems/${slug}`);
}
