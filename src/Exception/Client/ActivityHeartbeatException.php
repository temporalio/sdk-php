<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Exception\Client;

/**
 * Indicates that a heartbeat failed without a cancel request: the workflow is closed,
 * the activity timed out or the worker stops. The reason is in {@see getPrevious()}.
 *
 * It extends {@see ActivityCanceledException} only for backward compatibility.
 * In the next major version, it will extend {@see ActivityCompletionException}.
 */
final class ActivityHeartbeatException extends ActivityCanceledException {}
