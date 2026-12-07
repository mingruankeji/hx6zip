#include <QAction>
#include <QApplication>
#include <QFile>
#include <QPluginLoader>
#include <QThread>
#include <QUrl>
#include <menu-plugin-iface.h>

static void check(bool condition, const char *message)
{
    if (!condition)
        qFatal("%s", message);
}

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    check(argc == 2, "Expected the Peony plugin path");
    const QString logPath = qEnvironmentVariable("HX6ZIP_PLUGIN_TEST_LOG");
    check(!logPath.isEmpty(), "Expected an isolated test launcher and log path");
    QFile::remove(logPath);

    QPluginLoader loader(QString::fromLocal8Bit(argv[1]));
    QObject *instance = loader.instance();
    if (!instance)
        qFatal("Could not load plugin: %s", qPrintable(loader.errorString()));
    auto *plugin = qobject_cast<Peony::MenuPluginInterface *>(instance);
    check(plugin != nullptr, "Plugin does not implement Peony's menu interface");

    const QString path = QString::fromUtf8("/tmp/目录 hello.zip");
    const QString uri = QUrl::fromLocalFile(path).toString();
    const auto archive = plugin->menuActions(Peony::MenuPluginInterface::DirectoryView, {}, {uri});
    check(archive.size() == 7, "Archive should offer compression and extraction actions");
    archive.first()->trigger();
    QFile log(logPath);
    for (int i = 0; i < 100 && !log.exists(); ++i)
        QThread::msleep(20);
    check(log.open(QIODevice::ReadOnly), "Launcher did not receive arguments");
    check(log.readAll() == QByteArray("--create-zip\n") + path.toUtf8() + '\n',
          "Launcher did not preserve the path argument");
    qDeleteAll(archive);

    const QString textUri = QUrl::fromLocalFile(QStringLiteral("/tmp/file.txt")).toString();
    const auto files = plugin->menuActions(Peony::MenuPluginInterface::DirectoryView, {}, {uri, textUri});
    check(files.size() == 4, "Multiple files should only offer compression actions");
    qDeleteAll(files);
    check(plugin->menuActions(Peony::MenuPluginInterface::SideBar, {}, {uri}).isEmpty(),
          "Sidebar should not offer actions");
    check(plugin->menuActions(Peony::MenuPluginInterface::DirectoryView, {}, {}).isEmpty(),
          "Empty selection should not offer actions");
    check(plugin->menuActions(Peony::MenuPluginInterface::DirectoryView, {}, {"smb://host/file.zip"}).isEmpty(),
          "Remote files should not offer actions");
    plugin->setEnable(false);
    check(plugin->menuActions(Peony::MenuPluginInterface::DirectoryView, {}, {uri}).isEmpty(),
          "Disabled plugin should not offer actions");
    return 0;
}
