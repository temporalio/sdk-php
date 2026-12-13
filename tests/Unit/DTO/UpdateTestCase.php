<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO;

use Temporal\Client\Update\LifecycleStage;
use Temporal\Client\Update\UpdateOptions;
use Temporal\Client\Update\WaitPolicy;
use Temporal\Tests\Unit\AbstractUnit;

class UpdateTestCase extends AbstractUnit
{
    #[\Testo\Test]
    public function testCreateWithDefaults(): void
    {
        $options = UpdateOptions::new('test-update');

        \Testo\Assert::same($options->updateName, 'test-update');
        \Testo\Assert::same($options->waitPolicy->lifecycleStage, LifecycleStage::StageAccepted);
    }

    #[\Testo\Test]
    public function testCreateWithCustomWaitPolicy(): void
    {
        $options = UpdateOptions::new('test-update', LifecycleStage::StageCompleted);

        \Testo\Assert::same($options->updateName, 'test-update');
        \Testo\Assert::same($options->waitPolicy->lifecycleStage, LifecycleStage::StageCompleted);
    }

    #[\Testo\Test]
    public function testWithUpdateName(): void
    {
        $options = UpdateOptions::new('test-update');
        $new = $options->withUpdateName('test-update-2');

        \Testo\Assert::notSame($new, $options);
        \Testo\Assert::same($options->updateName, 'test-update');
        \Testo\Assert::same($new->updateName, 'test-update-2');
    }

    #[\Testo\Test]
    public function testWithWaitPolicy(): void
    {
        $options = UpdateOptions::new('test-update');
        $new = $options->withWaitPolicy(WaitPolicy::new()->withLifecycleStage(LifecycleStage::StageCompleted));

        \Testo\Assert::notSame($new, $options);
        \Testo\Assert::same($options->waitPolicy->lifecycleStage, LifecycleStage::StageAccepted);
        \Testo\Assert::same($new->waitPolicy->lifecycleStage, LifecycleStage::StageCompleted);
    }

    #[\Testo\Test]
    public function testWithUpdateId(): void
    {
        $options = UpdateOptions::new('test-update');
        $new = $options->withUpdateId('test-update-id');

        \Testo\Assert::notSame($new, $options);
        \Testo\Assert::null($options->updateId);
        \Testo\Assert::same($new->updateId, 'test-update-id');
    }

    #[\Testo\Test]
    public function testWithResultType(): void
    {
        $options = UpdateOptions::new('test-update');
        $new = $options->withResultType('array');

        \Testo\Assert::notSame($new, $options);
        \Testo\Assert::null($options->resultType);
        \Testo\Assert::same($new->resultType, 'array');
    }

    #[\Testo\Test]
    public function testWithFirstExecutionRunId(): void
    {
        $options = UpdateOptions::new('test-update');
        $new = $options->withFirstExecutionRunId('test-run-id');

        \Testo\Assert::notSame($new, $options);
        \Testo\Assert::null($options->firstExecutionRunId);
        \Testo\Assert::same($new->firstExecutionRunId, 'test-run-id');
    }
}
