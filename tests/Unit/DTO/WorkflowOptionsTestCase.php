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
use Temporal\Api\Common\V1\SearchAttributes;
use Temporal\Client\WorkflowOptions;
use Temporal\Common\IdReusePolicy;
use Temporal\Common\MethodRetry;
use Temporal\Common\RetryOptions;
use Temporal\Common\TypedSearchAttributes;
use Temporal\Common\Uuid;
use Temporal\Common\WorkflowIdConflictPolicy;
use Temporal\DataConverter\DataConverter;

class WorkflowOptionsTestCase extends AbstractDTOMarshalling
{
    /**
     * @throws \ReflectionException
     */
    #[\Testo\Test]
    public function testMarshalling(): void
    {
        $dto = new WorkflowOptions();
        $expected = [
            'WorkflowID'               => $dto->workflowId,
            'TaskQueue'                => 'default',
            'EnableEagerStart'         => false,
            'WorkflowExecutionTimeout' => 0,
            'WorkflowRunTimeout'       => 0,
            'WorkflowStartDelay'       => 0,
            'WorkflowTaskTimeout'      => 0,
            'WorkflowIDReusePolicy'    => 2,
            'WorkflowIdConflictPolicy' => [
                'name' => 'Unspecified',
                'value' => 0,
            ],
            'RetryPolicy'              => null,
            'CronSchedule'             => null,
            'Memo'                     => null,
            'SearchAttributes'         => null,
            'StaticDetails'            => '',
            'StaticSummary'            => '',
            'Priority' => [
                'priority_key' => 0,
                'fairness_key' => '',
                'fairness_weight' => 0.0,
            ],
            'VersioningOverride' => null,
        ];

        $result = $this->marshal($dto);
        unset($result['typedSearchAttributes']);

        \Testo\Assert::same($result, $expected);
    }

    #[\Testo\Test]
    public function testWorkflowIdChangesNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withWorkflowId(Uuid::v4()), $dto);
    }

    #[\Testo\Test]
    public function testTaskQueueChangesNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withTaskQueue(Uuid::v4()), $dto);
    }

    #[\Testo\Test]
    public function testEagerStateNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($newDto = $dto->withEagerStart(), $dto);
        \Testo\Assert::false($dto->eagerStart);
        \Testo\Assert::true($newDto->eagerStart);
    }

    #[\Testo\Test]
    public function testWorkflowExecutionTimeoutChangesNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withWorkflowExecutionTimeout(
            CarbonInterval::days(42)
        ), $dto);
    }

    #[\Testo\Test]
    public function testWorkflowRunTimeoutChangesNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withWorkflowRunTimeout(
            CarbonInterval::days(42)
        ), $dto);
    }

    #[\Testo\Test]
    public function testWorkflowTaskTimeoutChangesNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withWorkflowTaskTimeout(
            CarbonInterval::seconds(10)
        ), $dto);
    }

    #[\Testo\Test]
    public function testWorkflowStartDelayChangesNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withWorkflowStartDelay(
            CarbonInterval::seconds(10)
        ), $dto);
    }

    #[\Testo\Test]
    public function testWorkflowIdReusePolicyChangesNotMutateStateUsingConstant(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withWorkflowIdReusePolicy(
            IdReusePolicy::POLICY_ALLOW_DUPLICATE
        ), $dto);
    }

    #[\Testo\Test]
    public function testWorkflowIdReusePolicyChangesNotMutateStateUsingEnum(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withWorkflowIdReusePolicy(
            IdReusePolicy::AllowDuplicateFailedOnly
        ), $dto);
        \Testo\Assert::same($dto->workflowIdReusePolicy, IdReusePolicy::AllowDuplicateFailedOnly->value);
    }

    #[\Testo\Test]
    public function testWorkflowIdConflictPolicy(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($newDto = $dto->withWorkflowIdConflictPolicy(
            WorkflowIdConflictPolicy::Fail
        ), $dto);
        \Testo\Assert::same($dto->workflowIdConflictPolicy, WorkflowIdConflictPolicy::Unspecified);
        \Testo\Assert::same($newDto->workflowIdConflictPolicy, WorkflowIdConflictPolicy::Fail);
    }

    #[\Testo\Test]
    public function testRetryOptionsChangesNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withRetryOptions(
            RetryOptions::new()
        ), $dto);
    }

    #[\Testo\Test]
    public function testCronScheduleChangesNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withCronSchedule('* * * * *'), $dto);
    }

    #[\Testo\Test]
    public function testMemoChangesNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withMemo([1, 2, 3]), $dto);
    }

    #[\Testo\Test]
    public function testSearchAttributesChangesNotMutateState(): void
    {
        $dto = new WorkflowOptions();

        \Testo\Assert::notSame($dto->withSearchAttributes([1, 2, 3]), $dto);
    }

    #[\Testo\Test]
    public function testEmptyMemoCasting(): void
    {
        $dto = new WorkflowOptions();
        \Testo\Assert::null($dto->toMemo(DataConverter::createDefault()));
    }

    #[\Testo\Test]
    public function testDoNotSetEmptyMemo(): void
    {
        $dto = WorkflowOptions::new()
            ->withMemo([]);

        \Testo\Assert::null($dto->toMemo(DataConverter::createDefault()));
    }

    #[\Testo\Test]
    public function testCantSetTypedSAIfUntypedExist(): void
    {
        $dto = WorkflowOptions::new()->withSearchAttributes([]);

        \Testo\Expect::exception(\LogicException::class);

        $dto->withTypedSearchAttributes(TypedSearchAttributes::empty());
    }

    #[\Testo\Test]
    public function testCantSetUntypedSAIfTypedExist(): void
    {
        $dto = WorkflowOptions::new()->withTypedSearchAttributes(TypedSearchAttributes::empty());

        \Testo\Expect::exception(\LogicException::class);

        $dto->withSearchAttributes([]);
    }

    #[\Testo\Test]
    public function testEmptySearchAttributesCasting(): void
    {
        $dto = new WorkflowOptions();
        \Testo\Assert::null($dto->toSearchAttributes(
            DataConverter::createDefault()
        ));
    }

    #[\Testo\Test]
    public function testSetUntypedSearchAttributesCasting(): void
    {
        $dto = WorkflowOptions::new()
            ->withSearchAttributes(['foo' => 'bar']);

        $result = $dto->toSearchAttributes(DataConverter::createDefault());

        \Testo\Assert::instanceOf($result, SearchAttributes::class);
        \Testo\Assert::count($result->getIndexedFields(), 1);
    }

    #[\Testo\Test]
    public function testSetTypedSearchAttributesCasting(): void
    {
        $dto = WorkflowOptions::new()
            ->withTypedSearchAttributes(TypedSearchAttributes::empty()->withUntypedValue('foo', 'bar'));

        $result = $dto->toSearchAttributes(DataConverter::createDefault());

        \Testo\Assert::instanceOf($result, SearchAttributes::class);
        \Testo\Assert::count($result->getIndexedFields(), 1);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryFillsDefaultRetryOptions(): void
    {
        $dto = WorkflowOptions::new()
            ->withRetryOptions(RetryOptions::new())
            ->mergeWith(new MethodRetry(maximumAttempts: 5));

        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 5);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryCreatesRetryOptionsWhenNull(): void
    {
        $dto = WorkflowOptions::new()->mergeWith(new MethodRetry(maximumAttempts: 5));

        \Testo\Assert::notNull($dto->retryOptions);
        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 5);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryKeepsUserDefinedFields(): void
    {
        $methodRetry = new MethodRetry(maximumAttempts: 5, maximumInterval: 30);
        $dto = WorkflowOptions::new()
            ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1))
            ->mergeWith($methodRetry);

        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 1);
        \Testo\Assert::same($dto->retryOptions->maximumInterval, $methodRetry->maximumInterval);
    }
}
