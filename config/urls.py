from django.contrib import admin
from django.urls import include, path

admin.site.site_header = "SQL Judge – Quản trị"

urlpatterns = [
    path("admin/", admin.site.urls),
    path("accounts/", include("accounts.urls")),
    path("accounts/", include("django.contrib.auth.urls")),
    path("submissions/", include("submissions.urls")),
    path("classes/", include("classrooms.urls")),
    path("contests/", include("contests.urls")),
    path("", include("problems.urls")),
]
