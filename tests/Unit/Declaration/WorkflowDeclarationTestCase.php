<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\Declaration;

use Carbon\CarbonInterval;
use Spiral\Attributes\AttributeReader;
use Temporal\Common\CronSchedule;
use Temporal\Internal\Declaration\Instantiator\WorkflowInstantiator;
use Temporal\Internal\Declaration\Prototype\WorkflowCollection;
use Temporal\Internal\Declaration\Prototype\WorkflowPrototype;
use Temporal\Internal\Declaration\Reader\WorkflowReader;
use Temporal\Tests\Unit\Declaration\Fixture\Inheritance\ExtendingWorkflow;
use Temporal\Tests\Unit\Declaration\Fixture\SimpleWorkflow;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithAnotherDynamic;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithConstructor;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithCron;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithCronAndRetry;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithCustomName;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithDynamic;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithoutHandler;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithQueries;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithRetry;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithSignals;
use Temporal\Tests\Unit\Declaration\Fixture\WorkflowWithWorkflowInit;
use Temporal\Tests\Workflow\AggregatedWorkflowImpl;

#[\Testo\Filter\Group('unit', 'declaration')]
class WorkflowDeclarationTestCase extends AbstractDeclaration
{
    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithoutHandler(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(WorkflowWithoutHandler::class);

        \Testo\Assert::null($prototype->getHandler());
    }

    /** @throws \ReflectionException */
    #[\Testo\Test]
    public function testDynamicWorkflow(): void
    {
        $reader = new WorkflowReader(new AttributeReader());

        \Testo\Assert::true($reader->fromClass(WorkflowWithDynamic::class)->isDynamic());
        \Testo\Assert::false($reader->fromClass(SimpleWorkflow::class)->isDynamic());
    }

    /** @throws \ReflectionException */
    #[\Testo\Test]
    public function testMultipleDynamicWorkflowsAreRejected(): void
    {
        $reader = new WorkflowReader(new AttributeReader());
        $collection = new WorkflowCollection();
        $collection->add($reader->fromClass(WorkflowWithDynamic::class));

        \Testo\Expect::exception(\LogicException::class);
        $collection->add($reader->fromClass(WorkflowWithAnotherDynamic::class));
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithoutCron(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(SimpleWorkflow::class);

        \Testo\Assert::null($prototype->getCronSchedule());
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithCron(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(WorkflowWithCron::class);

        \Testo\Assert::notNull($prototype->getCronSchedule());
        \Testo\Assert::equals($prototype->getCronSchedule(), new CronSchedule('@daily'));
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithoutRetry(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(SimpleWorkflow::class);

        \Testo\Assert::null($prototype->getMethodRetry());
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithRetry(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(WorkflowWithRetry::class);

        \Testo\Assert::notNull($prototype->getMethodRetry());
        \Testo\Assert::equals($prototype->getMethodRetry()->initialInterval->f, CarbonInterval::microsecond(42)->f);
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithCronAndRetry(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(WorkflowWithCronAndRetry::class);

        \Testo\Assert::notNull($prototype->getCronSchedule());
        \Testo\Assert::notNull($prototype->getMethodRetry());

        \Testo\Assert::equals($prototype->getCronSchedule(), new CronSchedule('@monthly'));
        $this->assertEqualIntervals(CarbonInterval::microsecond(42), $prototype->getMethodRetry()->initialInterval);
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithoutQueries(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(SimpleWorkflow::class);

        \Testo\Assert::count($prototype->getQueryHandlers(), 0);
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithQueries(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(WorkflowWithQueries::class);

        $queries = \array_keys($prototype->getQueryHandlers());
        \Testo\Assert::same($queries, ['a', 'b']);
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithoutSignals(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(SimpleWorkflow::class);

        \Testo\Assert::count($prototype->getSignalHandlers(), 0);
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithSignals(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(WorkflowWithSignals::class);

        $signals = \array_keys($prototype->getSignalHandlers());

        \Testo\Assert::same($signals, ['a', 'b']);
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowHandlerDefaultNaming(WorkflowReader $reader): void
    {
        $withoutName = $reader->fromClass(SimpleWorkflow::class);

        \Testo\Assert::same($withoutName->getID(), 'SimpleWorkflow');
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowHandlerWithName(WorkflowReader $reader): void
    {
        $prototype = $reader->fromClass(WorkflowWithCustomName::class);

        \Testo\Assert::same($prototype->getID(), 'ExampleWorkflowName');
    }

    /**
     * @param WorkflowReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('workflowReaderDataProvider')]
    #[\Testo\Test]
    public function testWorkflowWithInitConstructor(WorkflowReader $reader): void
    {
        \Testo\Assert::true($reader->fromClass(WorkflowWithWorkflowInit::class)->hasInitializer());
        \Testo\Assert::false($reader->fromClass(WorkflowWithConstructor::class)->hasInitializer());
    }

    #[\Testo\Test]
    public function testHierarchicalWorkflow(): void
    {
        $instantiator = new WorkflowInstantiator();

        $instance = $instantiator->instantiate(
            new WorkflowPrototype(
                'extending',
                new \ReflectionMethod(ExtendingWorkflow::class, 'handler'),
                new \ReflectionClass(ExtendingWorkflow::class),
            ),
        );

        \Testo\Assert::instanceOf($instance->getContext(), ExtendingWorkflow::class);
    }

    #[\Testo\Test]
    public function testWorkflowWithInterface(): void
    {
        $reader = new WorkflowReader(new AttributeReader());

        $result = $reader->fromClass(AggregatedWorkflowImpl::class);

        \Testo\Assert::same($result->getID(), 'AggregatedWorkflow');
    }

    #[\Testo\Test]
    public function testInstantiateWorkflowWithInterface(): void
    {
        $instantiator = new WorkflowInstantiator();
        $reader = new WorkflowReader(new AttributeReader());
        $prototype = $reader->fromClass(AggregatedWorkflowImpl::class);

        $instance = $instantiator->instantiate($prototype);

        \Testo\Assert::instanceOf($instance->getContext(), AggregatedWorkflowImpl::class);
        \Testo\Assert::same($prototype->getID(), 'AggregatedWorkflow');
    }
}
