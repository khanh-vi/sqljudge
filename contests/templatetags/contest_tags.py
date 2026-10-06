from django import template

register = template.Library()


@register.filter
def duration_hm(td):
    """timedelta -> "2 giờ 30 phút"."""
    minutes = int(td.total_seconds() // 60)
    hours, minutes = divmod(minutes, 60)
    parts = []
    if hours:
        parts.append(f"{hours} giờ")
    if minutes or not hours:
        parts.append(f"{minutes} phút")
    return " ".join(parts)
