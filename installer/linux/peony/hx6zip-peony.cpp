#include <QAction>
#include <QFileInfo>
#include <QLocale>
#include <QMessageBox>
#include <QProcess>
#include <QSet>
#include <QUrl>
#include <menu-plugin-iface.h>

class Hx6ZipMenu : public QObject, public Peony::MenuPluginInterface {
    Q_OBJECT
    Q_PLUGIN_METADATA(IID MenuPluginInterface_iid)
    Q_INTERFACES(Peony::MenuPluginInterface)

public:
    PluginType pluginType() override { return MenuPlugin; }
    const QString name() override { return QStringLiteral("Hx6Zip"); }
    const QString description() override { return QStringLiteral("Hx6Zip archive actions"); }
    const QIcon icon() override { return QIcon::fromTheme(QStringLiteral("hx6zip")); }
    void setEnable(bool enable) override { enabled_ = enable; }
    bool isEnable() override { return enabled_; }
    QString testPlugin() override { return QStringLiteral("Hx6Zip"); }

    QList<QAction *> menuActions(Types types, const QString &, const QStringList &selectionUris) override
    {
        QList<QAction *> actions;
        if (!enabled_ || (types != DirectoryView && types != DesktopWindow) || selectionUris.isEmpty())
            return actions;

        QStringList paths;
        for (const QString &uri : selectionUris) {
            const QUrl url(uri);
            if (!url.isLocalFile())
                return actions;
            paths.append(url.toLocalFile());
        }

        const bool chinese = QLocale::system().language() == QLocale::Chinese;
        auto add = [&](const char *flag, const char *english, const char *chineseName) {
            auto *action = new QAction(chinese ? QString::fromUtf8(chineseName) : QString::fromUtf8(english), nullptr);
            const QStringList arguments = QStringList{QString::fromLatin1(flag)} + paths;
            QObject::connect(action, &QAction::triggered, action, [arguments, chinese]() {
                if (!QProcess::startDetached(QStringLiteral("/usr/bin/hx6zip"), arguments)) {
                    QMessageBox::warning(nullptr, QStringLiteral("Hx6Zip"),
                        chinese ? QString::fromUtf8("无法启动 Hx6Zip。") : QStringLiteral("Could not start Hx6Zip."));
                }
            });
            actions.append(action);
        };

        add("--create-zip", "Hx6Zip: Create ZIP", "Hx6Zip：压缩为 ZIP");
        add("--create-7z", "Hx6Zip: Create 7z", "Hx6Zip：压缩为 7z");
        add("--create-each-zip", "Hx6Zip: Create separate ZIPs", "Hx6Zip：分别压缩为 ZIP");
        add("--add-to-archive", "Hx6Zip: Add to archive...", "Hx6Zip：添加到压缩文件...");

        static const QSet<QString> archiveSuffixes = {
            QStringLiteral("zip"), QStringLiteral("7z"), QStringLiteral("rar"),
            QStringLiteral("cab"), QStringLiteral("iso"), QStringLiteral("tar"),
            QStringLiteral("gz"), QStringLiteral("tgz"), QStringLiteral("bz2"),
            QStringLiteral("tbz"), QStringLiteral("tbz2"), QStringLiteral("xz"),
            QStringLiteral("txz"), QStringLiteral("zst"), QStringLiteral("zstd"),
            QStringLiteral("lz"), QStringLiteral("lzma"), QStringLiteral("tlz"),
            QStringLiteral("cpio"), QStringLiteral("jar"), QStringLiteral("war"),
            QStringLiteral("ipa"), QStringLiteral("apk"), QStringLiteral("appx"),
            QStringLiteral("xpi")
        };
        if (paths.size() == 1 && !QFileInfo(paths.first()).isDir() &&
            archiveSuffixes.contains(QFileInfo(paths.first()).suffix().toLower())) {
            add("--extract-here", "Hx6Zip: Extract here", "Hx6Zip：解压到此处");
            add("--extract-folder", "Hx6Zip: Extract to folder", "Hx6Zip：解压到同名文件夹");
            add("--extract-to", "Hx6Zip: Choose extraction location...", "Hx6Zip：选择解压位置...");
        }
        return actions;
    }

private:
    bool enabled_ = true;
};

#include "hx6zip-peony.moc"
