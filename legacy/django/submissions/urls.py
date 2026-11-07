from django.urls import path

from . import views

urlpatterns = [
    path("", views.submission_list, name="submission_list"),
    path("new/<slug:code>/", views.create, name="submission_create"),
    path("<int:pk>/", views.submission_detail, name="submission_detail"),
    path("<int:pk>/status/", views.status, name="submission_status"),
]
