<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO;

use Temporal\Common\IdReusePolicy;
use Temporal\Common\MethodRetry;
use Temporal\Common\RetryOptions;
use Temporal\Workflow\ChildWorkflowCancellationType;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ParentClosePolicy;

class ChildWorkflowOptionsTestCase extends AbstractDTOMarshalling
{
    /**
     * @throws \ReflectionException
     */
    #[\Testo\Test]
    public function testMarshalling(): void
    {
        $dto = new ChildWorkflowOptions();

        $expected = [
            'Namespace'                => 'default',
            'WorkflowID'               => null,
            'TaskQueueName'            => 'default',
            'WorkflowExecutionTimeout' => 0,
            'WorkflowRunTimeout'       => 0,
            'WorkflowTaskTimeout'      => 0,
            'WaitForCancellation'      => false,
            'WorkflowIDReusePolicy'    => 2,
            'RetryPolicy'              => null,
            'CronSchedule'             => null,
            'ParentClosePolicy'        => 1,
            'Memo'                     => null,
            'SearchAttributes'         => null,
            'StaticDetails'            => '',
            'StaticSummary'            => '',
            'Priority' => [
                'priority_key' => 0,
                'fairness_key' => '',
                'fairness_weight' => 0.0,
            ],
        ];

        \Testo\Assert::same($this->marshal($dto), $expected);
    }

    #[\Testo\Test]
    public function testWorkflowIdReusePolicyChangesNotMutateStateUsingConstant(): void
    {
        $dto = new ChildWorkflowOptions();

        \Testo\Assert::notSame($dto->withWorkflowIdReusePolicy(
            IdReusePolicy::POLICY_ALLOW_DUPLICATE
        ), $dto);
    }

    #[\Testo\Test]
    public function testWorkflowIdReusePolicyChangesNotMutateStateUsingEnum(): void
    {
        $dto = new ChildWorkflowOptions();

        \Testo\Assert::notSame($dto->withWorkflowIdReusePolicy(
            IdReusePolicy::AllowDuplicateFailedOnly
        ), $dto);
        \Testo\Assert::same($dto->workflowIdReusePolicy, IdReusePolicy::AllowDuplicateFailedOnly->value);
    }

    #[\Testo\Test]
    public function testParentClosePolicyChangesNotMutateStateUsingConstant(): void
    {
        $dto = new ChildWorkflowOptions();

        \Testo\Assert::notSame($dto->withParentClosePolicy(
            ParentClosePolicy::POLICY_ABANDON
        ), $dto);
    }

    #[\Testo\Test]
    public function testParentClosePolicyChangesNotMutateStateUsingEnum(): void
    {
        $dto = new ChildWorkflowOptions();

        \Testo\Assert::notSame($dto->withParentClosePolicy(
            ParentClosePolicy::Terminate
        ), $dto);
        \Testo\Assert::same($dto->parentClosePolicy, ParentClosePolicy::Terminate->value);
    }

    #[\Testo\Test]
    public function testChildWorkflowCancellationTypeChangesNotMutateStateUsingConstant(): void
    {
        $dto = new ChildWorkflowOptions();

        \Testo\Assert::notSame($dto->withChildWorkflowCancellationType(
            ChildWorkflowCancellationType::WAIT_CANCELLATION_COMPLETED
        ), $dto);
    }

    #[\Testo\Test]
    public function testChildWorkflowCancellationTypeChangesNotMutateStateUsingEnum(): void
    {
        $dto = new ChildWorkflowOptions();

        \Testo\Assert::notSame($dto->withChildWorkflowCancellationType(
            ChildWorkflowCancellationType::WaitCancellationCompleted
        ), $dto);
        \Testo\Assert::same($dto->cancellationType, ChildWorkflowCancellationType::TryCancel->value);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryFillsDefaultRetryOptions(): void
    {
        $dto = ChildWorkflowOptions::new()
            ->withRetryOptions(RetryOptions::new())
            ->mergeWith(new MethodRetry(maximumAttempts: 5));

        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 5);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryCreatesRetryOptionsWhenNull(): void
    {
        $dto = ChildWorkflowOptions::new()->mergeWith(new MethodRetry(maximumAttempts: 5));

        \Testo\Assert::notNull($dto->retryOptions);
        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 5);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryKeepsUserDefinedFields(): void
    {
        $methodRetry = new MethodRetry(maximumAttempts: 5, maximumInterval: 30);
        $dto = ChildWorkflowOptions::new()
            ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1))
            ->mergeWith($methodRetry);

        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 1);
        \Testo\Assert::same($dto->retryOptions->maximumInterval, $methodRetry->maximumInterval);
    }
}
