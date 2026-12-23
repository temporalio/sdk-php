<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO;

use Temporal\Activity\ActivityInfo;
use Temporal\Common\MethodRetry;

class ActivityInfoTestCase extends AbstractDTOMarshalling
{
    /**
     * @throws \ReflectionException
     */
    public function testMarshalling(): void
    {
        $dto = new ActivityInfo();

        $expected = [
            'TaskToken'         => \base64_encode('00000000-0000-0000-0000-000000000000'),
            'WorkflowType'      => null,
            'WorkflowNamespace' => 'default',
            'WorkflowExecution' => null,
            'ActivityID'        => '0',
            'ActivityRunID'     => '',
            'Namespace'         => 'default',
            'ActivityType'      => [
                'Name' => '',
            ],
            'TaskQueue'         => 'default',
            'HeartbeatTimeout'  => 0,
            'ScheduledTime'     => $dto->scheduledTime->format('Y-m-d\TH:i:s.uP'),
            'StartedTime'       => $dto->startedTime->format('Y-m-d\TH:i:s.uP'),
            'Deadline'          => $dto->deadline->format('Y-m-d\TH:i:s.uP'),
            'Attempt'           => 1,
            'Priority' => [
                'priority_key' => 0,
                'fairness_key' => '',
                'fairness_weight' => 0.0,
            ],
            'RetryPolicy' => null,
        ];

        $this->assertSame($expected, $this->marshal($dto));
    }

    public function testMergeWithKeepsUnmarshalledRetryOptions(): void
    {
        $info = $this->unmarshalWithRetryPolicy();

        $merged = $info->retryOptions->mergeWith(new MethodRetry(
            initialInterval: 5,
            maximumInterval: 7,
            maximumAttempts: 9,
        ));

        $this->assertSame(1.0, (float) $merged->initialInterval->totalSeconds);
        $this->assertSame(60.0, (float) $merged->maximumInterval->totalSeconds);
        $this->assertSame(3, $merged->maximumAttempts);
    }

    public function testMergeWithFillsDefaultUnmarshalledRetryOptions(): void
    {
        $info = $this->unmarshalWithRetryPolicy();

        $merged = $info->retryOptions->mergeWith(new MethodRetry(
            backoffCoefficient: 3.0,
            nonRetryableExceptions: [\LogicException::class],
        ));

        $this->assertSame(3.0, $merged->backoffCoefficient);
        $this->assertSame([\LogicException::class], $merged->nonRetryableExceptions);
    }

    private function unmarshalWithRetryPolicy(): ActivityInfo
    {
        return $this->unmarshal([
            'RetryPolicy' => [
                'InitialInterval' => 1_000_000_000,
                'BackoffCoefficient' => 2.0,
                'MaximumInterval' => 60_000_000_000,
                'MaximumAttempts' => 3,
                'NonRetryableErrorTypes' => null,
            ],
        ], new ActivityInfo());
    }
}
