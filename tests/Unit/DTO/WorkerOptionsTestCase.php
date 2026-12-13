<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO;

use Temporal\Common\Versioning\VersioningBehavior;
use Temporal\Common\Versioning\WorkerDeploymentVersion;
use Temporal\Worker\WorkerDeploymentOptions;
use Temporal\Worker\WorkerOptions;
use Temporal\Worker\WorkflowPanicPolicy;

class WorkerOptionsTestCase extends AbstractDTOMarshalling
{
    /**
     * @throws \ReflectionException
     */
    #[\Testo\Test]
    public function testMarshalling(): void
    {
        $dto = new WorkerOptions();

        $expected = [
            'MaxConcurrentActivityExecutionSize' => 0,
            'WorkerActivitiesPerSecond' => 0.0,
            'MaxConcurrentLocalActivityExecutionSize' => 0,
            'WorkerLocalActivitiesPerSecond' => 0.0,
            'TaskQueueActivitiesPerSecond' => 0.0,
            'MaxConcurrentActivityTaskPollers' => 0,
            'MaxConcurrentWorkflowTaskExecutionSize' => 0,
            'MaxConcurrentWorkflowTaskPollers' => 0,
            'MaxConcurrentNexusTaskExecutionSize' => 0,
            'MaxConcurrentNexusTaskPollers' => 0,
            'EnableLoggingInReplay' => false,
            'StickyScheduleToStartTimeout' => null,
            'WorkflowPanicPolicy' => 0,
            'WorkerStopTimeout' => null,
            'EnableSessionWorker' => false,
            'SessionResourceID' => null,
            'MaxConcurrentSessionExecutionSize' => 1000,
            'DisableWorkflowWorker' => false,
            'LocalActivityWorkerOnly' => false,
            'Identity' => "",
            'DeadlockDetectionTimeout' => null,
            'MaxHeartbeatThrottleInterval' => null,
            'DisableEagerActivities' => false,
            'MaxConcurrentEagerActivityExecutionSize' => 0,
            'MaxEagerActivityReservationsPerWorkflowTask' => null,
            'DisablePayloadErrorLimit' => false,
            'DisableRegistrationAliasing' => false,
            'BuildID' => "",
            'DeploymentOptions' => null,
            'UseBuildIDForVersioning' => false,
        ];

        \Testo\Assert::equals($this->marshal($dto), $expected);
    }

    #[\Testo\Test]
    public function testDeploymentOptionsDefaultsToNull(): void
    {
        \Testo\Assert::null(WorkerOptions::new()->deploymentOptions);
    }

    #[\Testo\Test]
    public function testDeploymentOptionsNoUse(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withDeploymentOptions(
            WorkerDeploymentOptions::new()
                ->withUseVersioning(false),
        );

        \Testo\Assert::notSame($result, $dto);
        $options = $this->marshal($result)['DeploymentOptions'];

        \Testo\Assert::false($options['UseVersioning']);
        \Testo\Assert::same($options['DefaultVersioningBehavior'], VersioningBehavior::Unspecified->value);
        \Testo\Assert::null($options['Version']);
    }

    #[\Testo\Test]
    public function testDeploymentOptionsUseVersion(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withDeploymentOptions(
            WorkerDeploymentOptions::new()
                ->withUseVersioning(true)
                ->withVersion(WorkerDeploymentVersion::new('foo', 'bar'))
                ->withDefaultVersioningBehavior(VersioningBehavior::AutoUpgrade),
        );

        \Testo\Assert::notSame($result, $dto);
        $options = $this->marshal($result)['DeploymentOptions'];

        \Testo\Assert::true($options['UseVersioning']);
        \Testo\Assert::same($options['DefaultVersioningBehavior'], VersioningBehavior::AutoUpgrade->value);
        \Testo\Assert::same($options['Version'], ['DeploymentName' => 'foo', 'BuildId' => 'bar']);
    }

    #[\Testo\Test]
    public function testMaxConcurrentActivityExecutionSize(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxConcurrentActivityExecutionSize(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->maxConcurrentActivityExecutionSize, 0);
        \Testo\Assert::same($result->maxConcurrentActivityExecutionSize, 10);
    }

    #[\Testo\Test]
    public function testWorkerActivitiesPerSecond(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withWorkerActivitiesPerSecond(10.0);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->workerActivitiesPerSecond, 0.0);
        \Testo\Assert::same($result->workerActivitiesPerSecond, 10.0);
    }

    #[\Testo\Test]
    public function testMaxConcurrentLocalActivityExecutionSize(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxConcurrentLocalActivityExecutionSize(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->maxConcurrentLocalActivityExecutionSize, 0);
        \Testo\Assert::same($result->maxConcurrentLocalActivityExecutionSize, 10);
    }

    #[\Testo\Test]
    public function testWorkerLocalActivitiesPerSecond(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withWorkerLocalActivitiesPerSecond(10.0);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->workerLocalActivitiesPerSecond, 0.0);
        \Testo\Assert::same($result->workerLocalActivitiesPerSecond, 10.0);
    }

    #[\Testo\Test]
    public function testTaskQueueActivitiesPerSecond(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withTaskQueueActivitiesPerSecond(10.0);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->taskQueueActivitiesPerSecond, 0.0);
        \Testo\Assert::same($result->taskQueueActivitiesPerSecond, 10.0);
    }

    #[\Testo\Test]
    public function testMaxConcurrentActivityTaskPollers(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxConcurrentActivityTaskPollers(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->maxConcurrentActivityTaskPollers, 0);
        \Testo\Assert::same($result->maxConcurrentActivityTaskPollers, 10);
    }

    #[\Testo\Test]
    public function testMaxConcurrentWorkflowTaskExecutionSize(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxConcurrentWorkflowTaskExecutionSize(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->maxConcurrentWorkflowTaskExecutionSize, 0);
        \Testo\Assert::same($result->maxConcurrentWorkflowTaskExecutionSize, 10);
    }

    #[\Testo\Test]
    public function testMaxConcurrentWorkflowTaskPollers(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxConcurrentWorkflowTaskPollers(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->maxConcurrentWorkflowTaskPollers, 0);
        \Testo\Assert::same($result->maxConcurrentWorkflowTaskPollers, 10);
    }

    #[\Testo\Test]
    public function testMaxConcurrentNexusTaskExecutionSize(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxConcurrentNexusTaskExecutionSize(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->maxConcurrentNexusTaskExecutionSize, 0);
        \Testo\Assert::same($result->maxConcurrentNexusTaskExecutionSize, 10);
    }

    #[\Testo\Test]
    public function testMaxConcurrentNexusTaskPollers(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxConcurrentNexusTaskPollers(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->maxConcurrentNexusTaskPollers, 0);
        \Testo\Assert::same($result->maxConcurrentNexusTaskPollers, 10);
    }

    #[\Testo\Test]
    public function testEnableLoggingInReplay(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withEnableLoggingInReplay(true);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::false($dto->enableLoggingInReplay);
        \Testo\Assert::true($result->enableLoggingInReplay);
    }

    #[\Testo\Test]
    public function testStickyScheduleToStartTimeout(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withStickyScheduleToStartTimeout(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::null($dto->stickyScheduleToStartTimeout);
        \Testo\Assert::same($result->stickyScheduleToStartTimeout->seconds, 10);
    }

    #[\Testo\Test]
    public function testWorkflowPanicPolicy(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withWorkflowPanicPolicy(WorkflowPanicPolicy::FailWorkflow);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->workflowPanicPolicy, WorkflowPanicPolicy::BlockWorkflow);
        \Testo\Assert::same($result->workflowPanicPolicy, WorkflowPanicPolicy::FailWorkflow);
    }

    #[\Testo\Test]
    public function testWorkerStopTimeout(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withWorkerStopTimeout(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::null($dto->workerStopTimeout);
        \Testo\Assert::same($result->workerStopTimeout->seconds, 10);
    }

    #[\Testo\Test]
    public function testEnableSessionWorker(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withEnableSessionWorker(true);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::false($dto->enableSessionWorker);
        \Testo\Assert::true($result->enableSessionWorker);
    }

    #[\Testo\Test]
    public function testSessionResourceID(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withSessionResourceID('test');

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::null($dto->sessionResourceId);
        \Testo\Assert::same($result->sessionResourceId, 'test');
    }

    #[\Testo\Test]
    public function testMaxConcurrentSessionExecutionSize(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxConcurrentSessionExecutionSize(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->maxConcurrentSessionExecutionSize, 1000);
        \Testo\Assert::same($result->maxConcurrentSessionExecutionSize, 10);
    }

    #[\Testo\Test]
    public function testDisableWorkflowWorker(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withDisableWorkflowWorker(true);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::false($dto->disableWorkflowWorker);
        \Testo\Assert::true($result->disableWorkflowWorker);
    }

    #[\Testo\Test]
    public function testLocalActivityWorkerOnly(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withLocalActivityWorkerOnly(true);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::false($dto->localActivityWorkerOnly);
        \Testo\Assert::true($result->localActivityWorkerOnly);
    }

    #[\Testo\Test]
    public function testIdentity(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withIdentity('test');

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->identity, '');
        \Testo\Assert::same($result->identity, 'test');
    }

    #[\Testo\Test]
    public function testDeadlockDetectionTimeout(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withDeadlockDetectionTimeout(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::null($dto->deadlockDetectionTimeout);
        \Testo\Assert::same($result->deadlockDetectionTimeout->seconds, 10);
    }

    #[\Testo\Test]
    public function testMaxHeartbeatThrottleInterval(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxHeartbeatThrottleInterval(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::null($dto->maxHeartbeatThrottleInterval);
        \Testo\Assert::same($result->maxHeartbeatThrottleInterval->seconds, 10);
    }

    #[\Testo\Test]
    public function testDisableEagerActivities(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withDisableEagerActivities(true);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::false($dto->disableEagerActivities);
        \Testo\Assert::true($result->disableEagerActivities);
    }

    #[\Testo\Test]
    public function testMaxConcurrentEagerActivityExecutionSize(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxConcurrentEagerActivityExecutionSize(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->maxConcurrentEagerActivityExecutionSize, 0);
        \Testo\Assert::same($result->maxConcurrentEagerActivityExecutionSize, 10);
    }

    #[\Testo\Test]
    public function testMaxEagerActivityReservationsPerWorkflowTask(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withMaxEagerActivityReservationsPerWorkflowTask(10);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::null($dto->maxEagerActivityReservationsPerWorkflowTask);
        \Testo\Assert::same($result->maxEagerActivityReservationsPerWorkflowTask, 10);
        \Testo\Assert::same($this->marshal($result)['MaxEagerActivityReservationsPerWorkflowTask'], 10);
    }

    #[\Testo\Test]
    public function testMaxEagerActivityReservationsPerWorkflowTaskRejectsNonPositive(): void
    {
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('MaxEagerActivityReservationsPerWorkflowTask must be positive; '
        . 'use withDisableEagerActivities() to disable eager activity execution.');

        (new WorkerOptions())->withMaxEagerActivityReservationsPerWorkflowTask(0);
    }

    #[\Testo\Test]
    public function testDisablePayloadErrorLimit(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withDisablePayloadErrorLimit();

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::false($dto->disablePayloadErrorLimit);
        \Testo\Assert::true($result->disablePayloadErrorLimit);
        \Testo\Assert::true($this->marshal($result)['DisablePayloadErrorLimit']);
    }

    #[\Testo\Test]
    public function testDisableRegistrationAliasing(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withDisableRegistrationAliasing(true);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::false($dto->disableRegistrationAliasing);
        \Testo\Assert::true($result->disableRegistrationAliasing);
    }

    #[\Testo\Test]
    public function testBuildID(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withBuildID('test');

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::same($dto->buildID, '');
        \Testo\Assert::same($result->buildID, 'test');
    }

    #[\Testo\Test]
    public function testUseBuildIDForVersioning(): void
    {
        $dto = new WorkerOptions();
        $result = $dto->withUseBuildIDForVersioning(true);

        \Testo\Assert::notSame($result, $dto);
        \Testo\Assert::false($dto->useBuildIDForVersioning);
        \Testo\Assert::true($result->useBuildIDForVersioning);
    }
}
