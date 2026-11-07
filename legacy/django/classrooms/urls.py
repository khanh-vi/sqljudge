from django.urls import path

from . import views

urlpatterns = [
    path("", views.classroom_list, name="classroom_list"),
    path("new/", views.classroom_create, name="classroom_create"),
    path("join/", views.classroom_join, name="classroom_join"),
    path("<slug:code>/", views.classroom_detail, name="classroom_detail"),
    path("<slug:code>/edit/", views.classroom_edit, name="classroom_edit"),
    path("<slug:code>/reset-code/", views.classroom_reset_code, name="classroom_reset_code"),
    path("<slug:code>/members/<int:user_id>/remove/", views.member_remove, name="member_remove"),
    path("<slug:code>/assignments/new/", views.assignment_create, name="assignment_create"),
    path("<slug:code>/assignments/<int:pk>/", views.assignment_detail, name="assignment_detail"),
    path("<slug:code>/assignments/<int:pk>/edit/", views.assignment_edit, name="assignment_edit"),
    path("<slug:code>/assignments/<int:pk>/scores/", views.assignment_scores_view,
         name="assignment_scores"),
    path("<slug:code>/assignments/<int:pk>/problems/<slug:problem_code>/",
         views.assignment_problem, name="assignment_problem"),
]
