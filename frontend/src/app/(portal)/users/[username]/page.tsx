import { notFound } from 'next/navigation';
import { getDataProvider } from '@/services/data-provider';
import { UserProfileView } from '@/components/portal/UserProfileView';

interface UserPublicProfilePageProps {
  params: Promise<{ username: string }>;
}

export default async function UserPublicProfilePage({ params }: UserPublicProfilePageProps) {
  // Comply with Next.js 15 async params
  const { username } = await params;
  const provider = getDataProvider();

  const [user, submissions] = await Promise.all([
    provider.getUserByUsername(username),
    provider.getSubmissions(15),
  ]);

  if (!user) {
    notFound();
  }

  const userSubmissions = submissions.filter((s) => s.username.toLowerCase() === user.username.toLowerCase());

  return <UserProfileView user={user} recentSubmissions={userSubmissions.length > 0 ? userSubmissions : submissions} />;
}
