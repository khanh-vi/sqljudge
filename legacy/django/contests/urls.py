from django.urls import path

from . import views

urlpatterns = [
    path("", views.contest_list, name="contest_list"),
    path("<slug:code>/", views.contest_detail, name="contest_detail"),
    path("<slug:code>/register/", views.contest_register, name="contest_register"),
    path("<slug:code>/scoreboard/", views.contest_scoreboard, name="contest_scoreboard"),
    path("<slug:code>/unfreeze/", views.contest_unfreeze, name="contest_unfreeze"),
    path("<slug:code>/problems/<str:label>/", views.contest_problem, name="contest_problem"),
]
