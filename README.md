<div align="center">
  <a href="https://github.com/fenKss/llgc">
    <img src="https://raw.githubusercontent.com/fenKss/llgc/master/assets/logo.svg" alt="llgc logo" width="120" height="120">
  </a>

  <h1>llgc</h1>
  <p><strong>Лёгкий нативный Linux-клиент для чатов с OpenAI-совместимыми API</strong></p>
  <p>Красивый интерфейс · Локальное хранение · Поддержка стриминга и рассуждений</p>

  <div>
    <a href="https://github.com/fenKss/llgc/releases">
      <img src="https://img.shields.io/github/v/release/fenKss/llgc?style=flat-square&color=7c6cf0" alt="Release">
    </a>
    <a href="https://github.com/fenKss/llgc/actions/workflows/ci.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/fenKss/llgc/ci.yml?branch=main&style=flat-square&label=CI" alt="CI">
    </a>
    <a href="https://github.com/fenKss/llgc/blob/master/LICENSE">
      <img src="https://img.shields.io/github/license/fenKss/llgc?style=flat-square&color=9a8dff" alt="License">
    </a>
    <a href="https://www.rust-lang.org/">
      <img src="https://img.shields.io/badge/rust-1.75+-7c6cf0?style=flat-square&logo=rust" alt="Rust">
    </a>
    <a href="https://github.com/fenKss/llgc/issues">
      <img src="https://img.shields.io/github/issues/fenKss/llgc?style=flat-square&color=f0646a" alt="Issues">
    </a>
  </div>
</div>

---

## ✨ Возможности

| Возможность | Описание |
|-------------|----------|
| 🎨 **Нативный GUI** | Построен на [Iced](https://iced.rs) — быстрый, отзывчивый интерфейс без Electron |
| 🔌 **OpenAI-совместимые API** | Работает с Ollama, LM Studio, vLLM, LocalAI, OpenRouter, Groq и любым сервером, реализующим `/v1/chat/completions` и `/v1/models` |
| 💬 **Множество провайдеров** | Добавляйте сколько угодно эндпоинтов, переключайтесь между ними в два клика |
| ⚡ **Стриминг ответов** | Токены появляются по мере генерации с индикатором активности |
| 🧠 **Отображение рассуждений** | Автоматическое разделение `<thinking>...</thinking>` и `reasoning_content` в сворачиваемые блоки |
| 📝 **Markdown + подсветка кода** | Полноценный рендеринг Markdown с синтаксической подсветкой |
| 🗄 **Локальная база (SQLite)** | Вся история чатов, провайдеры, пресеты и быстрые фразы хранятся в `~/.local/share/llgc/db.sqlite` |
| 📥 **Импорт / Экспорт** | Сохраняйте чаты в JSON и загружайте обратно (поддерживается вставка JSON в UI) |
| 🎯 **Пресеты системных промптов** | Сохраняйте и мгновенно переключайте заготовки промптов для разных задач |
| 💬 **Быстрые фразы** | Сохраняйте частые сообщения в настройках и отправляйте их одним нажатием под полем ввода |
| 🌓 **Темы** | Системная / Светлая / Тёмная — с живым переключением без перезапуска |
| 🔤 **Шрифты и масштаб** | Любой системный шрифт, размер текста 12–24 px |
| ⌨ **Горячие клавиши** | `Enter` — отправить, `Shift+Enter` — перенос строки, фокус на компоузере по умолчанию |
| ✏ **Редактирование сообщений** | Исправляйте свои и чужие сообщения прямо в чате |
| ♻ **Перегенерация** | Одной кнопкой просите модель ответить заново |
| 🔍 **Инспектор обмена** | Просмотр сырого запроса и ответа API для отладки |
| 🐳 **Docker** | Запуск в контейнере с пробросом X11/Wayland за минуту |

---

## 📸 Скриншоты

<div align="center">
  <img src="https://raw.githubusercontent.com/fenKss/llgc/master/assets/screenshot-chat.svg" alt="Chat screen" width="800">
  <p><em>Основной экран чата с тёмной темой</em></p>
  <br>
  <img src="https://raw.githubusercontent.com/fenKss/llgc/master/assets/screenshot-settings.svg" alt="Settings screen" width="800">
  <p><em>Панель параметров: модель, температура, системный промпт, пресеты</em></p>
  <br>
  <img src="https://raw.githubusercontent.com/fenKss/llgc/master/assets/screenshot-providers.svg" alt="Providers screen" width="800">
  <p><em>Управление провайдерами с проверкой подключения и списком моделей</em></p>
</div>

---

## 🚀 Быстрый старт

### Вариант 1: Docker (рекомендуется)

```bash
# Клонируем и запускаем
git clone https://github.com/fenKss/llgc
cd llgc
make run
```

Приложение соберётся в контейнере и откроет окно на вашем рабочем столе (пробрасываются `DISPLAY`, `WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR`).


### Вариант 2: Локальная сборка (Rust 1.75+)

```bash
# Зависимости Ubuntu/Debian
sudo apt install -y libvulkan-dev libwayland-dev libx11-dev libxcb1-dev \
                    libxcursor-dev libxi-dev libxkbcommon-dev pkg-config \
                    libfontconfig1-dev fontconfig fonts-dejavu-core fonts-noto-core

# Зависимости Fedora
sudo dnf install -y vulkan-loader-devel wayland-devel libxcb-devel \
                    libxcursor-devel libxi-devel libxkbcommon-devel \
                    fontconfig-devel dejavu-fonts-all google-noto-fonts

# Сборка
cargo build --release
./target/release/llgc
```

---

## ⚙️ Настройка

### 1. Добавьте провайдера

1. Откройте боковую панель → **«Провайдеры»** (или `Ctrl+P` в будущем)
2. Нажмите **"+ Новый провайдер"**
3. Заполните:
   - **Имя** — любое, например `Ollama` или `LocalAI`
   - **Адрес** — базовый URL до `/v1`, например `http://localhost:11434/v1`
   - **API Key** — оставьте пустым для локальных серверов, или вставьте токен для OpenRouter / Groq / OpenAI
4. Нажмите **«Проверить»** — llgc подтянет список доступных моделей
5. Сохраните

> **Популярные эндпоинты:**
> - **Ollama:** `http://localhost:11434/v1`
> - **LM Studio:** `http://localhost:1234/v1`
> - **LocalAI:** `http://localhost:8080/v1`
> - **OpenRouter:** `https://openrouter.ai/api/v1` (нужен ключ)
> - **Groq:** `https://api.groq.com/openai/v1` (нужен ключ)

### 2. Создайте чат

1. Нажмите **«+ Новый чат»** в сайдбаре
2. В правой панели («Параметры») выберите провайдера и модель
3. При желании задайте **системный промпт**, температуру, `top_p`, лимит токенов
4. Начните общение!

### 3. Добавьте быстрые фразы

1. Откройте боковую панель → **«Настройки»**
2. В блоке **«Быстрые фразы»** введите фразу и нажмите **«Добавить»** (или `Enter`)
3. Повторите для всех сообщений, которые отправляете часто
4. Вернитесь в чат — фразы появятся чипами прямо под полем ввода

Нажатие на чип сразу отправляет фразу. Список общий для всех чатов и хранится локально. Уже набранный в компоузере черновик при этом не затирается. Удалить фразу можно кнопкой `×` рядом с ней в настройках.

> **Примеры:** «Объясни простыми словами», «Продолжай», «Сделай краткое резюме», «Переведи на английский».

---

**Ключевые решения:**
- **Sipper** — стриминг токенов без блокировки UI (`iced::task::sip`)
- **ThinkSplit** — инкрементальный парсинг тегов рассуждений между чанками
- **Iced Selection + Markdown** — копируемые сообщения с подсветкой кода
- **SQLite + rusqlite** — zero-deps встраиваемая БД с миграциями при старте

---

## 🛠 Разработка

```bash
# Запуск тестов
cargo test

# Проверка форматирования и линтинг
cargo fmt --check
cargo clippy -- -D warnings

# Сборка релиза
cargo build --release

# Запуск из Docker (с пересборкой)
docker compose run --rm llgc cargo build --release
```

### Структура базы данных

```sql
-- Провайдеры
providers: id, name, base_url, api_key

-- Пресеты промптов
prompts: id, name, body, updated_at

-- Чаты
chats: id, title, provider_id, model, system_prompt, temperature, top_p,
       top_p_enabled, max_tokens, stream, history_limit, updated_at

-- Сообщения
messages: id, chat_id, role, content, reasoning, model, position

-- Настройки: тема, шрифт, размеры панелей, быстрые фразы
settings: key, value
-- Ключ quick_phrases хранит JSON-массив быстрых фраз
```


## 🤝 Вклад в проект

Приветствуются Issues и PR! Перед отправкой:

1. `cargo fmt && cargo clippy`
2. `cargo test`
3. Опишите изменения в PR


## 📄 Лицензия

**MIT License** — см. [LICENSE](LICENSE).

Свободное использование, модификация и распространение.

---

## 🙏 Благодарности

- [Iced](https://github.com/iced-rs/iced) — потрясающий GUI-фреймворк
- [iced-selection](https://github.com/iced-rs/selection) — выделяемый текст и Markdown
- [sipper](https://github.com/hecrj/sipper) — элегантный стриминг в Iced
- [reqwest](https://github.com/seanmonstar/reqwest) — HTTP-клиент
- [rusqlite](https://github.com/rusqlite/rusqlite) — SQLite на Rust
- [Ollama](https://ollama.com), [LM Studio](https://lmstudio.ai) — лучшие способы запускать модели локально

---

<div align="center">
  <sub>Сделано с ❤️ для Linux-сообщества. Если проект полезен — поставьте ⭐ на GitHub!</sub>
</div>
