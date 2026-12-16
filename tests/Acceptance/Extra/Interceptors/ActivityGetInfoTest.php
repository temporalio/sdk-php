<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Interceptors\ActivityGetInfo;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Activity;
use Temporal\Activity\ActivityInfo;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Activity\ActivityOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Common\RetryOptions;
use Temporal\DataConverter\Type;
use Temporal\Interceptor\ActivityOutbound\GetInfoInput;
use Temporal\Interceptor\ActivityOutboundCallsInterceptor;
use Temporal\Interceptor\PipelineProvider;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\Trait\ActivityOutboundCallsInterceptorTrait;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(pipelineProvider: [WorkerServices::class, 'interceptors'])]
class ActivityGetInfoTest extends TestCase
{
    #[Test]
    public function activityReadsChangedInfoAndHeartbeatsWithOriginalToken(
        #[Stub('Extra_Interceptors_ActivityGetInfo')] WorkflowStubInterface $stub,
    ): void {
        self::assertSame('changed-token', $stub->getResult(Type::TYPE_STRING));
    }
}

class WorkerServices
{
    public static function interceptors(): PipelineProvider
    {
        return new SimplePipelineProvider([new ChangeTaskTokenInterceptor()]);
    }
}

final class ChangeTaskTokenInterceptor implements ActivityOutboundCallsInterceptor
{
    use ActivityOutboundCallsInterceptorTrait;

    public function getInfo(GetInfoInput $input, callable $next): ActivityInfo
    {
        $info = $next($input);
        $info->taskToken = 'changed-token';

        return $info;
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    #[WorkflowMethod(name: 'Extra_Interceptors_ActivityGetInfo')]
    public function handle()
    {
        return yield Workflow::executeActivity(
            'Extra_Interceptors_ActivityGetInfo.handler',
            [],
            ActivityOptions::new()
                ->withScheduleToCloseTimeout('10 seconds')
                ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)),
        );
    }
}

#[ActivityInterface(prefix: 'Extra_Interceptors_ActivityGetInfo.')]
class TestActivity
{
    #[ActivityMethod]
    public function handler(): string
    {
        Activity::heartbeat('details');

        return Activity::getInfo()->taskToken;
    }
}
