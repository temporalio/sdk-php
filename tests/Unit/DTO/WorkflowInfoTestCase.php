<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO;

use Temporal\Common\MethodRetry;
use Temporal\Common\RetryOptions;
use Temporal\Workflow\WorkflowInfo;

class WorkflowInfoTestCase extends AbstractDTOMarshalling
{
    /**
     * @throws \ReflectionException
     */
    public function testMarshalling(): void
    {
        $dto = new WorkflowInfo();

        $expected = [
            'WorkflowExecution' => [
                'ID' => '00000000-0000-0000-0000-000000000000',
                'RunID' => null,
            ],
            'WorkflowType' => [
                'Name' => ''
            ],
            'TaskQueueName' => 'default',
            'WorkflowExecutionTimeout' => 290304000000000000,
            'WorkflowRunTimeout' => 290304000000000000,
            'WorkflowTaskTimeout' => 290304000000000000,
            'Namespace' => 'default',
            'Attempt' => 1,
            'HistoryLength' => 0,
            'HistorySize' => 0,
            'ShouldContinueAsNew' => false,
            'CronSchedule' => null,
            'ContinuedExecutionRunID' => null,
            'FirstRunID' => null,
            'OriginalRunID' => null,
            'ParentWorkflowNamespace' => null,
            'RootWorkflowExecution' => null,
            'ParentWorkflowExecution' => null,
            'SearchAttributes' => null,
            'TypedSearchAttributes' => [],
            'Memo' => null,
            'BinaryChecksum' => '',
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

    public function testMergeWithUnmarshalledRetryOptionsEqualsMergeWithBuiltRetryOptions(): void
    {
        $methodRetry = new MethodRetry(
            initialInterval: 5,
            maximumInterval: 7,
            maximumAttempts: 9,
            backoffCoefficient: 3.0,
            nonRetryableExceptions: [\LogicException::class],
        );
        $control = RetryOptions::new()
            ->withInitialInterval(1)
            ->withBackoffCoefficient(2.0)
            ->withMaximumInterval(60)
            ->withMaximumAttempts(3)
            ->mergeWith($methodRetry);

        $merged = $this->unmarshalWithRetryPolicy()->retryOptions->mergeWith($methodRetry);

        $this->assertSame($this->marshal($control), $this->marshal($merged));
    }

    private function unmarshalWithRetryPolicy(): WorkflowInfo
    {
        return $this->unmarshal([
            'RetryPolicy' => [
                'InitialInterval' => 1_000_000_000,
                'BackoffCoefficient' => 2.0,
                'MaximumInterval' => 60_000_000_000,
                'MaximumAttempts' => 3,
                'NonRetryableErrorTypes' => null,
            ],
        ], new WorkflowInfo());
    }
}
