"""Shared CSS for a clean modern Streamlit UI."""

CUSTOM_CSS = """
<style>
    @import url('https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&display=swap');

    html, body, [class*="css"] {
        font-family: 'Inter', system-ui, -apple-system, sans-serif;
    }

    .main-header {
        background: linear-gradient(135deg, #1877F2 0%, #0d47a1 55%, #42b72a 100%);
        padding: 1.4rem 1.6rem;
        border-radius: 16px;
        color: white;
        margin-bottom: 1.2rem;
        box-shadow: 0 8px 24px rgba(24, 119, 242, 0.25);
    }
    .main-header h1 {
        margin: 0;
        font-size: 1.75rem;
        font-weight: 700;
        color: white !important;
    }
    .main-header p {
        margin: 0.35rem 0 0 0;
        opacity: 0.92;
        font-size: 0.95rem;
    }

    .metric-card {
        background: #ffffff;
        border: 1px solid #e8eef5;
        border-radius: 14px;
        padding: 1rem 1.1rem;
        box-shadow: 0 2px 10px rgba(16, 24, 40, 0.04);
        height: 100%;
    }
    .metric-card .label {
        color: #667085;
        font-size: 0.8rem;
        font-weight: 500;
        text-transform: uppercase;
        letter-spacing: 0.04em;
    }
    .metric-card .value {
        color: #101828;
        font-size: 1.8rem;
        font-weight: 700;
        margin-top: 0.2rem;
    }

    .status-pill {
        display: inline-block;
        padding: 0.2rem 0.65rem;
        border-radius: 999px;
        font-size: 0.78rem;
        font-weight: 600;
    }
    .status-published { background: #d1fadf; color: #027a48; }
    .status-scheduled { background: #dbeafe; color: #175cd3; }
    .status-pending, .status-publishing { background: #fef0c7; color: #b54708; }
    .status-failed { background: #fee4e2; color: #b42318; }
    .status-draft { background: #f2f4f7; color: #344054; }
    .status-active { background: #d1fadf; color: #027a48; }
    .status-inactive { background: #f2f4f7; color: #667085; }
    .status-error, .status-awaiting_login { background: #fef0c7; color: #b54708; }

    .log-row {
        border-left: 4px solid #d0d5dd;
        padding: 0.55rem 0.8rem;
        margin-bottom: 0.45rem;
        background: #f9fafb;
        border-radius: 0 10px 10px 0;
        font-size: 0.9rem;
    }
    .log-SUCCESS { border-left-color: #12b76a; background: #f6fef9; }
    .log-ERROR { border-left-color: #f04438; background: #fffbfa; }
    .log-WARNING { border-left-color: #f79009; background: #fffcf5; }
    .log-INFO { border-left-color: #2e90fa; background: #f5faff; }

    div[data-testid="stSidebar"] {
        background: linear-gradient(180deg, #0b1f3a 0%, #122a4a 100%);
    }
    div[data-testid="stSidebar"] * {
        color: #e8eef8 !important;
    }
    div[data-testid="stSidebar"] .stRadio label {
        padding: 0.35rem 0.5rem;
        border-radius: 8px;
    }

    .footer-note {
        color: #98a2b3;
        font-size: 0.8rem;
        margin-top: 2rem;
        text-align: center;
    }

    .badge-safe {
        display: inline-block;
        background: #ecfdf3;
        color: #027a48;
        border: 1px solid #abefc6;
        border-radius: 999px;
        padding: 0.15rem 0.65rem;
        font-size: 0.78rem;
        font-weight: 600;
    }
    .badge-risk {
        display: inline-block;
        background: #fffaeb;
        color: #b54708;
        border: 1px solid #fedf89;
        border-radius: 999px;
        padding: 0.15rem 0.65rem;
        font-size: 0.78rem;
        font-weight: 600;
    }

    /* Soften default streamlit blocks */
    .stButton > button {
        border-radius: 10px;
        font-weight: 600;
    }
</style>
"""


def status_pill(status: str) -> str:
    s = (status or "draft").lower()
    return f'<span class="status-pill status-{s}">{s}</span>'
