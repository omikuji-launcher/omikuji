#pragma once

#include <QtCore/QMutex>
#include <QtCore/QSemaphore>
#include <QtCore/QThread>
#include <QtCore/QUrl>
#include <QtGui/QImage>
#include <QtQml/qqmlregistration.h>
#include <QtQuick/QQuickItem>

#include <memory>

class ThreadedAnimatedImage : public QQuickItem {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QUrl source READ source WRITE setSource NOTIFY sourceChanged FINAL)
    Q_PROPERTY(bool ready READ ready NOTIFY statusChanged FINAL)
    Q_PROPERTY(bool failed READ failed NOTIFY statusChanged FINAL)

public:
    explicit ThreadedAnimatedImage(QQuickItem* parent = nullptr);
    ~ThreadedAnimatedImage() override;

    QUrl source() const { return m_source; }
    void setSource(const QUrl& source);
    bool ready() const { return m_status == Status::Ready; }
    bool failed() const { return m_status == Status::Failed; }

signals:
    void sourceChanged();
    void statusChanged();

protected:
    QSGNode* updatePaintNode(QSGNode* old, UpdatePaintNodeData*) override;
    void geometryChange(const QRectF& now, const QRectF& before) override;

private:
    enum class Status { Loading, Ready, Failed };

    void setStatus(Status status);
    void start();
    void stop();
    void decode(const QString& path);
    void publish(QImage frame);
    void showLatest();
    QRectF coveredArea() const;

    QUrl m_source;
    Status m_status = Status::Loading;
    QImage m_frame;
    bool m_frameChanged = false;

    std::unique_ptr<QThread> m_decoder;
    QSemaphore m_stopRequest;
    QMutex m_latestLock;
    QImage m_latest;
};
