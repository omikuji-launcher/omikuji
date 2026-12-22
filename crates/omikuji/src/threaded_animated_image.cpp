#include "threaded_animated_image.h"

#include <QtCore/QDeadlineTimer>
#include <QtCore/QMutexLocker>
#include <QtGui/QImageReader>
#include <QtQml/QQmlFile>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGImageNode>

#include <algorithm>
#include <utility>

namespace {

constexpr int kMinFrameMs = 10;

} // namespace

ThreadedAnimatedImage::ThreadedAnimatedImage(QQuickItem* parent) : QQuickItem(parent) {
    setFlag(ItemHasContents);
}

ThreadedAnimatedImage::~ThreadedAnimatedImage() {
    stop();
}

void ThreadedAnimatedImage::setSource(const QUrl& source) {
    if (source == m_source) {
        return;
    }
    stop();
    m_source = source;
    m_latest = {};
    m_frame = {};
    setStatus(Status::Loading);
    update();
    emit sourceChanged();
    if (!m_source.isEmpty()) {
        start();
    }
}

void ThreadedAnimatedImage::setStatus(Status status) {
    if (status == m_status) {
        return;
    }
    m_status = status;
    emit statusChanged();
}

void ThreadedAnimatedImage::start() {
    const QString path = QQmlFile::urlToLocalFileOrQrc(m_source);
    m_decoder.reset(QThread::create([this, path] { decode(path); }));
    m_decoder->start();
}

void ThreadedAnimatedImage::stop() {
    if (!m_decoder) {
        return;
    }
    m_stopRequest.release();
    m_decoder->wait();
    m_decoder.reset();
    m_stopRequest.tryAcquire(m_stopRequest.available());
}

void ThreadedAnimatedImage::decode(const QString& path) {
    QImageReader reader(path);
    QDeadlineTimer due(0);
    int framesThisLoop = 0;

    while (true) {
        QImage frame = reader.read();
        if (frame.isNull()) {
            if (framesThisLoop == 0) {
                QMetaObject::invokeMethod(this, [this] { setStatus(Status::Failed); });
            }
            if (framesThisLoop < 2) {
                return;
            }
            reader.setFileName(path);
            framesThisLoop = 0;
            continue;
        }
        ++framesThisLoop;
        frame.convertTo(QImage::Format_ARGB32_Premultiplied);
        if (m_stopRequest.tryAcquire(1, due)) {
            return;
        }
        publish(std::move(frame));
        due = std::max(due + std::max(reader.nextImageDelay(), kMinFrameMs),
                       QDeadlineTimer::current());
    }
}

void ThreadedAnimatedImage::publish(QImage frame) {
    {
        const QMutexLocker lock(&m_latestLock);
        m_latest = std::move(frame);
    }
    QMetaObject::invokeMethod(this, &ThreadedAnimatedImage::showLatest);
}

void ThreadedAnimatedImage::showLatest() {
    {
        const QMutexLocker lock(&m_latestLock);
        if (m_latest.isNull()) {
            return;
        }
        m_frame = std::exchange(m_latest, {});
    }
    m_frameChanged = true;
    update();
    setStatus(Status::Ready);
}

QRectF ThreadedAnimatedImage::coveredArea() const {
    const QRectF full = m_frame.rect();
    QRectF area(QPointF(), size().scaled(full.size(), Qt::KeepAspectRatio));
    area.moveCenter(full.center());
    return area;
}

QSGNode* ThreadedAnimatedImage::updatePaintNode(QSGNode* old, UpdatePaintNodeData*) {
    if (m_frame.isNull() || size().isEmpty()) {
        delete old;
        return nullptr;
    }
    auto* node = static_cast<QSGImageNode*>(old);
    if (!node) {
        node = window()->createImageNode();
        node->setOwnsTexture(true);
        node->setFiltering(QSGTexture::Linear);
        node->setMipmapFiltering(QSGTexture::Linear);
    }
    if (m_frameChanged || !node->texture()) {
        node->setTexture(
            window()->createTextureFromImage(m_frame, QQuickWindow::TextureHasMipmaps));
        m_frameChanged = false;
    }
    node->setRect(boundingRect());
    node->setSourceRect(coveredArea());
    return node;
}

void ThreadedAnimatedImage::geometryChange(const QRectF& now, const QRectF& before) {
    QQuickItem::geometryChange(now, before);
    update();
}
