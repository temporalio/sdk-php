<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule\Mapper;

use Spiral\Attributes\AttributeReader;
use Temporal\Api\Enums\V1\ScheduleOverlapPolicy;
use Temporal\Api\Workflow\V1\NewWorkflowExecutionInfo;
use Temporal\Client\Schedule;
use Temporal\Api\Schedule\V1;
use Temporal\Common\IdReusePolicy;
use Temporal\Common\RetryOptions;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedCollection;
use Temporal\Internal\Mapper\ScheduleMapper;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;

#[\Testo\Codecov\Covers(\Temporal\Internal\Mapper\ScheduleMapper::class)]
final class WorkflowExecutionInfoMapperTestCase
{
    private DataConverterInterface $dataConverter;

    #[\Testo\Test]
    public function testToMessage(): void
    {
        $mapper = $this->createMapper();

        $schedule = $mapper->toMessage(
            Schedule\Schedule::new()->withAction(
                Schedule\Action\StartWorkflowAction::new('PingSite')
                    ->withInput(['google.com'])
                    ->withTaskQueue('default')
                    ->withRetryPolicy(
                        RetryOptions::new()
                            ->withMaximumAttempts(3)
                            ->withInitialInterval(\Carbon\CarbonInterval::seconds(10))
                            ->withMaximumInterval(\Carbon\CarbonInterval::seconds(20)),
                    )
                    ->withHeader(['foo' => 'bar'])
                    ->withWorkflowExecutionTimeout('40m')
                    ->withWorkflowRunTimeout('30m')
                    ->withWorkflowTaskTimeout('10m')
                    ->withMemo(['memo1' => 'memo-value1', 'memo2' => 'memo-value2'])
                    ->withSearchAttributes(['sAttr1' => 's-value1', 'sAttr2' => 's-value2'])
                    ->withWorkflowId('test-workflow-id')
                    ->withWorkflowIdReusePolicy(
                        IdReusePolicy::AllowDuplicateFailedOnly,
                    ),
            )->withSpec(
                Schedule\Spec\ScheduleSpec::new()
                    ->withCalendarList(
                        Schedule\Spec\CalendarSpec::new()
                            ->withSecond(6)->withMinute('*/6')->withHour('*/5')
                            ->withDayOfWeek('*/2')->withDayOfMonth('*/4')->withMonth('*/3')
                            ->withComment('test comment'),
                    )
                    ->withCronStringList('0 12 * * 5', '0 12 * * 1')
                    ->withIntervalList('2m', '3m')
                    ->withStartTime((new \DateTimeImmutable())->setTimestamp(172800))
                    ->withEndTime((new \DateTimeImmutable())->setTimestamp(2678400))
                    ->withJitter('10m')
                    ->withTimezoneData('America/New_York')
                    ->withTimezoneName('Europe/London'),
            )->withPolicies(
                Schedule\Policy\SchedulePolicies::new()
                    ->withCatchupWindow('10m')
                    ->withPauseOnFailure(true)
                    ->withOverlapPolicy(Schedule\Policy\ScheduleOverlapPolicy::CancelOther),
            )->withState(
                Schedule\Spec\ScheduleState::new()
                    ->withLimitedActions(true)
                    ->withRemainingActions(10)
                    ->withPaused(true)
                    ->withNotes('test notes'),
            ),
        );

        \Testo\Assert::instanceOf($schedule, V1\Schedule::class);
        $spec = $schedule->getSpec();
        $state = $schedule->getState();
        $policies = $schedule->getPolicies();
        \Testo\Assert::instanceOf($spec, V1\ScheduleSpec::class);
        \Testo\Assert::instanceOf($state, V1\ScheduleState::class);
        \Testo\Assert::instanceOf($policies, V1\SchedulePolicies::class);

        // Test Action
        \Testo\Assert::instanceOf($schedule->getAction(), V1\ScheduleAction::class);
        \Testo\Assert::same($schedule->getAction()->getAction(), 'start_workflow');
        $startWorkflow = $schedule->getAction()->getStartWorkflow();
        \Testo\Assert::instanceOf($startWorkflow, NewWorkflowExecutionInfo::class);
        \Testo\Assert::same($startWorkflow->getWorkflowType()->getName(), 'PingSite');
        \Testo\Assert::same($startWorkflow->getTaskQueue()->getName(), 'default');
        // Retry Policy
        \Testo\Assert::same($startWorkflow->getRetryPolicy()->getMaximumAttempts(), 3);
        \Testo\Assert::same($startWorkflow->getRetryPolicy()->getInitialInterval()->getSeconds(), 10);
        \Testo\Assert::same($startWorkflow->getRetryPolicy()->getMaximumInterval()->getSeconds(), 20);
        // Header
        \Testo\Assert::same(EncodedCollection::fromPayloadCollection(
            $startWorkflow->getHeader()->getFields(),
            $this->dataConverter,
        )->getValues(), ['foo' => 'bar']);
        \Testo\Assert::equals(EncodedCollection::fromPayloadCollection(
            $startWorkflow->getMemo()->getFields(),
            $this->dataConverter,
        )->getValues(), ['memo1' => 'memo-value1', 'memo2' => 'memo-value2']);
        \Testo\Assert::equals(EncodedCollection::fromPayloadCollection(
            $startWorkflow->getSearchAttributes()->getIndexedFields(),
            $this->dataConverter,
        )->getValues(), ['sAttr1' => 's-value1', 'sAttr2' => 's-value2']);
        \Testo\Assert::same($startWorkflow->getWorkflowId(), 'test-workflow-id');
        \Testo\Assert::same($startWorkflow->getWorkflowIdReusePolicy(), IdReusePolicy::AllowDuplicateFailedOnly->value);

        // Test Spec
        // Calendar
        $dto = $spec->getCalendar()[0];
        \Testo\Assert::instanceOf($dto, V1\CalendarSpec::class);
        \Testo\Assert::equals($dto->getComment(), 'test comment');
        \Testo\Assert::equals($dto->getSecond(), 6);
        \Testo\Assert::equals($dto->getMinute(), '*/6');
        \Testo\Assert::equals($dto->getHour(), '*/5');
        \Testo\Assert::equals($dto->getDayOfWeek(), '*/2');
        \Testo\Assert::equals($dto->getDayOfMonth(), '*/4');
        \Testo\Assert::equals($dto->getMonth(), '*/3');
        // Cron
        \Testo\Assert::equals($spec->getCronString()[0], '0 12 * * 5');
        \Testo\Assert::equals($spec->getCronString()[1], '0 12 * * 1');
        // Interval
        $dto = $spec->getInterval()[0];
        \Testo\Assert::instanceOf($dto, V1\IntervalSpec::class);
        \Testo\Assert::equals($dto->getInterval()->getSeconds(), 120);
        $dto = $spec->getInterval()[1];
        \Testo\Assert::instanceOf($dto, V1\IntervalSpec::class);
        \Testo\Assert::equals($dto->getInterval()->getSeconds(), 180);
        // StartTime and StopTime
        \Testo\Assert::equals($spec->getStartTime()->getSeconds(), 172800);
        \Testo\Assert::equals($spec->getEndTime()->getSeconds(), 2678400);
        // Jitter
        \Testo\Assert::equals($spec->getJitter()->getSeconds(), 600);
        // Timezone
        \Testo\Assert::equals($spec->getTimezoneData(), 'America/New_York');
        \Testo\Assert::equals($spec->getTimezoneName(), 'Europe/London');

        // Test Policies
        \Testo\Assert::equals($policies->getCatchupWindow()->getSeconds(), 600);
        \Testo\Assert::true($policies->getPauseOnFailure());
        \Testo\Assert::equals($policies->getOverlapPolicy(), ScheduleOverlapPolicy::SCHEDULE_OVERLAP_POLICY_CANCEL_OTHER);

        // Test State
        \Testo\Assert::true($state->getLimitedActions());
        \Testo\Assert::equals($state->getRemainingActions(), 10);
        \Testo\Assert::true($state->getPaused());
        \Testo\Assert::equals($state->getNotes(), 'test notes');
    }

    #[\Testo\Test]
    public function testToMessageEmptyValues(): void
    {
        $mapper = $this->createMapper();

        $schedule = $mapper->toMessage(
            Schedule\Schedule::new()->withAction(
                Schedule\Action\StartWorkflowAction::new('PingSite'),
            ),
        );

        \Testo\Assert::instanceOf($schedule, V1\Schedule::class);
        $spec = $schedule->getSpec();
        $state = $schedule->getState();
        $policies = $schedule->getPolicies();
        \Testo\Assert::instanceOf($spec, V1\ScheduleSpec::class);
        \Testo\Assert::instanceOf($state, V1\ScheduleState::class);
        \Testo\Assert::instanceOf($policies, V1\SchedulePolicies::class);

        // Test Action
        \Testo\Assert::instanceOf($schedule->getAction(), V1\ScheduleAction::class);
        \Testo\Assert::same($schedule->getAction()->getAction(), 'start_workflow');
        $startWorkflow = $schedule->getAction()->getStartWorkflow();
        \Testo\Assert::instanceOf($startWorkflow, NewWorkflowExecutionInfo::class);
        \Testo\Assert::same($startWorkflow->getWorkflowType()->getName(), 'PingSite');
        \Testo\Assert::same($startWorkflow->getTaskQueue()->getName(), 'default');
        // Retry Policy
        \Testo\Assert::same($startWorkflow->getRetryPolicy()->getMaximumAttempts(), 0);
        \Testo\Assert::null($startWorkflow->getRetryPolicy()->getInitialInterval());
        \Testo\Assert::null($startWorkflow->getRetryPolicy()->getMaximumInterval());
        // Header
        \Testo\Assert::same($startWorkflow->getHeader()->getFields()->count(), 0);
        \Testo\Assert::same($startWorkflow->getMemo()->getFields()->count(), 0);
        \Testo\Assert::same($startWorkflow->getSearchAttributes()->getIndexedFields()->count(), 0);
        \Testo\Assert::false(empty($startWorkflow->getWorkflowId()));
        \Testo\Assert::same($startWorkflow->getWorkflowIdReusePolicy(), IdReusePolicy::Unspecified->value);

        // Test Spec
        // Calendar
        \Testo\Assert::count($spec->getCalendar(), 0);
        // Cron
        \Testo\Assert::count($spec->getCronString(), 0);
        // Interval
        \Testo\Assert::count($spec->getInterval(), 0);
        // StartTime and StopTime
        \Testo\Assert::null($spec->getStartTime());
        \Testo\Assert::null($spec->getEndTime());
        // Jitter
        \Testo\Assert::equals($spec->getJitter()->getSeconds(), 0);
        // Timezone
        \Testo\Assert::true(empty($spec->getTimezoneData()));
        \Testo\Assert::true(empty($spec->getTimezoneName()));

        // Test Policies
        \Testo\Assert::equals($policies->getCatchupWindow()->getSeconds(), 60);
        \Testo\Assert::false($policies->getPauseOnFailure());
        \Testo\Assert::equals($policies->getOverlapPolicy(), ScheduleOverlapPolicy::SCHEDULE_OVERLAP_POLICY_UNSPECIFIED);

        // Test State
        \Testo\Assert::false($state->getLimitedActions());
        \Testo\Assert::same($state->getRemainingActions(), 0);
        \Testo\Assert::false($state->getPaused());
        \Testo\Assert::true(empty($state->getNotes()));
    }

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->dataConverter = DataConverter::createDefault();
    }

    private function createMapper(): ScheduleMapper
    {
        return new ScheduleMapper(
            $this->dataConverter,
            new Marshaller(new AttributeMapperFactory(new AttributeReader())),
        );
    }
}
