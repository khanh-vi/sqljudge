'use client';

import { ProfileView } from '@/components/ProfileView';
import { CURRENT_USERNAME } from '@/lib/ui';

export default function ProfilePage() {
  return <ProfileView username={CURRENT_USERNAME} />;
}
