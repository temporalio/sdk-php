<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO;

use Carbon\CarbonInterval;
use Temporal\Activity\ActivityCancellationType;
use Temporal\Activity\ActivityOptions;
use Temporal\Common\MethodRetry;
use Temporal\Common\RetryOptions;
use Temporal\Common\Uuid;

class ActivityOptionsTestCase extends AbstractDTOMarshalling
{
    /**
     * @throws \ReflectionException
     */
    #[\Testo\Test]
    public function testMarshalling(): void
    {
        $dto = new ActivityOptions();

        $expected = [
            'TaskQueueName'          => null,
            'ScheduleToCloseTimeout' => 0,
            'ScheduleToStartTimeout' => 0,
            'StartToCloseTimeout'    => 0,
            'HeartbeatTimeout'       => 0,
            'WaitForCancellation'    => false,
            'ActivityID'             => '',
            'RetryPolicy'            => null,
            'Priority' => [
                'priority_key' => 0,
                'fairness_key' => '',
                'fairness_weight' => 0.0,
            ],
            'Summary' => '',
        ];

        \Testo\Assert::same($this->marshal($dto), $expected);
    }

    #[\Testo\Test]
    public function testTaskQueueChangesNotMutateState(): void
    {
        $dto = new ActivityOptions();

        \Testo\Assert::notSame($dto->withTaskQueue(Uuid::v4()), $dto);
    }

    #[\Testo\Test]
    public function testScheduleToCloseTimeoutChangesNotMutateState(): void
    {
        $dto = new ActivityOptions();

        \Testo\Assert::notSame($dto->withScheduleToCloseTimeout(
            CarbonInterval::days(42)
        ), $dto);
    }

    #[\Testo\Test]
    public function testScheduleToStartTimeoutChangesNotMutateState(): void
    {
        $dto = new ActivityOptions();

        \Testo\Assert::notSame($dto->withScheduleToStartTimeout(
            CarbonInterval::days(42)
        ), $dto);
    }

    #[\Testo\Test]
    public function testStartToCloseTimeoutChangesNotMutateState(): void
    {
        $dto = new ActivityOptions();

        \Testo\Assert::notSame($dto->withStartToCloseTimeout(
            CarbonInterval::days(42)
        ), $dto);
    }

    #[\Testo\Test]
    public function testHeartbeatTimeoutChangesNotMutateState(): void
    {
        $dto = new ActivityOptions();

        \Testo\Assert::notSame($dto->withHeartbeatTimeout(
            CarbonInterval::days(42)
        ), $dto);
    }

    #[\Testo\Test]
    public function testCancellationTypeChangesNotMutateState(): void
    {
        $dto = new ActivityOptions();

        \Testo\Assert::notSame($dto->withCancellationType(
            ActivityCancellationType::ABANDON
        ), $dto);
    }

    #[\Testo\Test]
    public function testCancellationTypeChangesNotMutateStateUsingEnum(): void
    {
        $dto = new ActivityOptions();

        $new = $dto->withCancellationType(ActivityCancellationType::WaitCancellationCompleted);
        \Testo\Assert::notSame($new, $dto);
        \Testo\Assert::same($new->cancellationType, ActivityCancellationType::WAIT_CANCELLATION_COMPLETED);
    }

    #[\Testo\Test]
    public function testActivityIdChangesNotMutateState(): void
    {
        $dto = new ActivityOptions();

        \Testo\Assert::notSame($dto->withActivityId(
            Uuid::v4()
        ), $dto);
    }

    #[\Testo\Test]
    public function testRetryOptionsChangesNotMutateState(): void
    {
        $dto = new ActivityOptions();

        \Testo\Assert::notSame($dto->withRetryOptions(
            RetryOptions::new()
        ), $dto);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryFillsDefaultRetryOptions(): void
    {
        $dto = ActivityOptions::new()
            ->withRetryOptions(RetryOptions::new())
            ->mergeWith(new MethodRetry(maximumAttempts: 5));

        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 5);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryCreatesRetryOptionsWhenNull(): void
    {
        $dto = ActivityOptions::new()->mergeWith(new MethodRetry(maximumAttempts: 5));

        \Testo\Assert::notNull($dto->retryOptions);
        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 5);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryKeepsUserDefinedFields(): void
    {
        $methodRetry = new MethodRetry(maximumAttempts: 5, maximumInterval: 30);
        $dto = ActivityOptions::new()
            ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1))
            ->mergeWith($methodRetry);

        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 1);
        \Testo\Assert::same($dto->retryOptions->maximumInterval, $methodRetry->maximumInterval);
    }

    #[\Testo\Test]
    public function testMergeWithNullRetryDoesNotChangeRetryOptions(): void
    {
        $retry = RetryOptions::new()->withMaximumAttempts(7);
        $dto = ActivityOptions::new()->withRetryOptions($retry)->mergeWith(null);

        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 7);
    }

    #[\Testo\Test]
    public function testMergeWithDoesNotMutateState(): void
    {
        $dto = new ActivityOptions();

        \Testo\Assert::notSame($dto->mergeWith(new MethodRetry(maximumAttempts: 5)), $dto);
    }
}
