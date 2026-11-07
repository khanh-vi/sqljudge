import { getDataProvider } from '@/services/data-provider';
import { UserProfileView } from '@/components/portal/UserProfileView';

export const metadata = {
  title: 'My Profile — SQL Judge Platform',
  description: 'View your competitive rating, solved SQL problems, and skill mastery.',
};

export default async function ProfilePage() {
  const provider = getDataProvider();
  const [user, submissions] = await Promise.all([
    provider.getUserByUsername('sql_ninja'),
    provider.getSubmissions(10),
  ]);

  if (!user) {
    return <div className="p-8 text-center text-zinc-500 font-mono">Profile not found.</div>;
  }

  const userSubmissions = submissions.filter((s) => s.username === user.username || s.username === 'sql_ninja');

  return <UserProfileView user={user} recentSubmissions={userSubmissions.length > 0 ? userSubmissions : submissions} />;
}
