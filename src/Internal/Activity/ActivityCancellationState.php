<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Activity;

use Temporal\Activity\ActivityCancellationDetails;

/**
 * Cancellation state of a single activity invocation.
 *
 * The state is shared by all the clones of an {@see ActivityContext}, so a heartbeat response
 * is visible no matter which clone of the context has received it.
 *
 * @internal
 */
final class ActivityCancellationState
{
    /**
     * The first reason reported by the server. Once set, it doesn't change.
     */
    public ?ActivityCancellationDetails $details = null;

    /**
     * Whether the server has reported that cancellation of the activity was requested.
     *
     * Unlike {@see self::$details}, the flag is not limited to the first reported reason:
     * cancellation may be requested after the activity has been paused or reset.
     */
    public bool $cancelRequested = false;
}
