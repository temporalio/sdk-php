<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Router;

use Temporal\Activity;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\Client\ActivityCompletionException;
use Temporal\Exception\Failure\CanceledFailure;

#[ActivityInterface(prefix: 'CancellationActivity.')]
final class CancellationActivity
{
    #[ActivityMethod(name: 'ThrowCanceledFailure')]
    public function throwCanceledFailure(): void
    {
        throw new CanceledFailure('downstream call was canceled');
    }

    #[ActivityMethod(name: 'ThrowActivityCanceledException')]
    public function throwActivityCanceledException(): void
    {
        throw new ActivityCanceledException('downstream call was canceled');
    }

    #[ActivityMethod(name: 'Heartbeat')]
    public function heartbeat(): void
    {
        Activity::heartbeat('alive');
    }

    #[ActivityMethod(name: 'HeartbeatThenThrowCanceledFailure')]
    public function heartbeatThenThrowCanceledFailure(): void
    {
        try {
            Activity::heartbeat('alive');
        } catch (ActivityCompletionException) {
            // The activity acknowledges the reported reason by throwing a CanceledFailure.
        }

        throw new CanceledFailure('canceled');
    }

    #[ActivityMethod(name: 'HeartbeatTwiceThenThrowCanceledFailure')]
    public function heartbeatTwiceThenThrowCanceledFailure(): void
    {
        try {
            Activity::heartbeat('alive');
        } catch (ActivityCompletionException) {
            // The activity keeps running after the first reported reason.
        }

        try {
            Activity::heartbeat('alive');
        } catch (ActivityCompletionException) {
            // The activity acknowledges the reported reason by throwing a CanceledFailure.
        }

        throw new CanceledFailure('canceled');
    }

    #[ActivityMethod(name: 'ThrowRuntimeException')]
    public function throwRuntimeException(): void
    {
        throw new \RuntimeException('Failed');
    }
}
