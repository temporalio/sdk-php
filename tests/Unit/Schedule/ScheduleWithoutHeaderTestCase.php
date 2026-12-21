<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;
use Spiral\Attributes\AttributeReader;
use Temporal\Api\Common\V1\Payloads;
use Temporal\Api\Common\V1\RetryPolicy;
use Temporal\Api\Common\V1\WorkflowType;
use Temporal\Api\Schedule\V1\Schedule;
use Temporal\Api\Schedule\V1\ScheduleAction;
use Temporal\Api\Schedule\V1\SchedulePolicies;
use Temporal\Api\Schedule\V1\ScheduleSpec;
use Temporal\Api\Schedule\V1\ScheduleState;
use Temporal\Api\Sdk\V1\UserMetadata;
use Temporal\Api\Taskqueue\V1\TaskQueue;
use Temporal\Api\Workflow\V1\NewWorkflowExecutionInfo;
use Temporal\Api\Workflowservice\V1\DescribeScheduleResponse;
use Temporal\Client\Schedule\Info\ScheduleDescription;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Interceptor\HeaderInterface;
use Temporal\Internal\Mapper\ScheduleMapper;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Marshaller\ProtoToArrayConverter;
use Temporal\Internal\Marshaller\Type\EncodedCollectionType;

#[CoversClass(EncodedCollectionType::class)]
final class ScheduleWithoutHeaderTestCase extends TestCase
{
    private DataConverterInterface $converter;
    private Marshaller $marshaller;

    public function testDescriptionHasEmptyHeader(): void
    {
        $header = $this->describeScheduleWithoutHeader()->schedule->action->header;

        $this->assertInstanceOf(HeaderInterface::class, $header);
        $this->assertCount(0, $header);
    }

    public function testDescribedScheduleConvertsToMessage(): void
    {
        $schedule = $this->describeScheduleWithoutHeader()->schedule;

        $message = (new ScheduleMapper($this->converter, $this->marshaller))->toMessage($schedule);

        $startWorkflow = $message->getAction()->getStartWorkflow();
        $this->assertSame('test-workflow-id', $startWorkflow->getWorkflowId());
        $this->assertCount(0, $startWorkflow->getHeader()->getFields());
    }

    protected function setUp(): void
    {
        $this->converter = DataConverter::createDefault();
        $this->marshaller = new Marshaller(new AttributeMapperFactory(new AttributeReader()));
        parent::setUp();
    }

    private function describeScheduleWithoutHeader(): ScheduleDescription
    {
        $startWorkflow = (new NewWorkflowExecutionInfo())
            ->setWorkflowId('test-workflow-id')
            ->setWorkflowType((new WorkflowType())->setName('PingSite'))
            ->setTaskQueue((new TaskQueue())->setName('default'))
            ->setInput(new Payloads())
            ->setRetryPolicy((new RetryPolicy())->setMaximumAttempts(3))
            ->setUserMetadata(
                (new UserMetadata())
                    ->setSummary($this->converter->toPayload('test summary'))
                    ->setDetails($this->converter->toPayload('test details')),
            );
        $response = (new DescribeScheduleResponse())->setSchedule(
            (new Schedule())
                ->setSpec(new ScheduleSpec())
                ->setPolicies(new SchedulePolicies())
                ->setState(new ScheduleState())
                ->setAction((new ScheduleAction())->setStartWorkflow($startWorkflow)),
        );

        return $this->marshaller->unmarshal(
            (new ProtoToArrayConverter($this->converter))->convert($response),
            new ScheduleDescription(),
        );
    }
}
