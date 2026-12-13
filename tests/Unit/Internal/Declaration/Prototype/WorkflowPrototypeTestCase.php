<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Declaration\Prototype;

use Temporal\Common\CronSchedule;
use Temporal\Common\MethodRetry;
use Temporal\Internal\Declaration\Prototype\QueryDefinition;
use Temporal\Internal\Declaration\Prototype\SignalDefinition;
use Temporal\Internal\Declaration\Prototype\UpdateDefinition;
use Temporal\Internal\Declaration\Prototype\WorkflowPrototype;
use Temporal\Workflow\HandlerUnfinishedPolicy;
use Temporal\Workflow\ReturnType;

#[\Testo\Codecov\Covers(WorkflowPrototype::class)]
final class WorkflowPrototypeTestCase
{
    private \ReflectionClass $reflectionClass;
    private \ReflectionMethod $reflectionMethod;

    public static function provideInvalidWorkflowNames(): \Generator
    {
        yield 'workflow with builtin prefix' => ['__temporal_TestWorkflow'];
        yield 'workflow with exact builtin prefix' => ['__temporal_'];
        yield 'workflow with builtin prefix and suffix' => ['__temporal_workflow_test'];
    }

    public static function provideInvalidQueryNames(): \Generator
    {
        yield 'query with builtin prefix' => ['__temporal_testQuery'];
        yield 'query with exact builtin prefix' => ['__temporal_'];
        yield 'reserved stack trace query' => ['__stack_trace'];
        yield 'reserved enhanced stack trace query' => ['__enhanced_stack_trace'];
    }

    public static function provideInvalidSignalNames(): \Generator
    {
        yield 'signal with builtin prefix' => ['__temporal_testSignal'];
        yield 'signal with exact builtin prefix' => ['__temporal_'];
        yield 'signal with builtin prefix and suffix' => ['__temporal_signal_test'];
    }

    public static function provideInvalidUpdateNames(): \Generator
    {
        yield 'update with builtin prefix' => ['__temporal_testUpdate'];
        yield 'update with exact builtin prefix' => ['__temporal_'];
        yield 'update with builtin prefix and suffix' => ['__temporal_update_test'];
    }

    #[\Testo\Test]
    public function testConstructorCreatesWorkflowPrototypeWithValidName(): void
    {
        // Arrange
        $name = 'TestWorkflow';
        $handler = $this->reflectionMethod;
        $class = $this->reflectionClass;

        // Act
        $prototype = new WorkflowPrototype($name, $handler, $class);

        // Assert
        \Testo\Assert::same($prototype->getID(), $name);
        \Testo\Assert::same($prototype->getHandler(), $handler);
        \Testo\Assert::same($prototype->getClass(), $class);
        \Testo\Assert::false($prototype->hasInitializer());
        \Testo\Assert::null($prototype->getCronSchedule());
        \Testo\Assert::null($prototype->getMethodRetry());
        \Testo\Assert::null($prototype->getReturnType());
        \Testo\Assert::same($prototype->getQueryHandlers(), []);
        \Testo\Assert::same($prototype->getSignalHandlers(), []);
        \Testo\Assert::same($prototype->getUpdateHandlers(), []);
        \Testo\Assert::same($prototype->getValidateUpdateHandlers(), []);
    }

    #[\Testo\Test]
    public function testConstructorWithNullHandler(): void
    {
        // Arrange
        $name = 'TestWorkflow';
        $class = $this->reflectionClass;

        // Act
        $prototype = new WorkflowPrototype($name, null, $class);

        // Assert
        \Testo\Assert::same($prototype->getID(), $name);
        \Testo\Assert::null($prototype->getHandler());
        \Testo\Assert::same($prototype->getClass(), $class);
    }

    #[\Testo\Data\DataProvider('provideInvalidWorkflowNames')]
    #[\Testo\Test]
    public function testConstructorThrowsExceptionForInvalidWorkflowNames(string $invalidName): void
    {
        // Assert (before Act for exceptions)
        \Testo\Expect::exception(\InvalidArgumentException::class);

        // Act
        new WorkflowPrototype($invalidName, null, $this->reflectionClass);
    }

    #[\Testo\Test]
    public function testSetAndGetHasInitializer(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);

        // Act & Assert - Initially false
        \Testo\Assert::false($prototype->hasInitializer());

        // Act - Set to true
        $prototype->setHasInitializer(true);

        // Assert
        \Testo\Assert::true($prototype->hasInitializer());

        // Act - Set back to false
        $prototype->setHasInitializer(false);

        // Assert
        \Testo\Assert::false($prototype->hasInitializer());
    }

    #[\Testo\Test]
    public function testSetAndGetCronSchedule(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $cronSchedule = new CronSchedule('0 0 * * *'); // Every day at midnight

        // Act & Assert - Initially null
        \Testo\Assert::null($prototype->getCronSchedule());

        // Act - Set cron schedule
        $prototype->setCronSchedule($cronSchedule);

        // Assert
        \Testo\Assert::same($prototype->getCronSchedule(), $cronSchedule);

        // Act - Set to null
        $prototype->setCronSchedule(null);

        // Assert
        \Testo\Assert::null($prototype->getCronSchedule());
    }

    #[\Testo\Test]
    public function testSetAndGetMethodRetry(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $methodRetry = MethodRetry::new();

        // Act & Assert - Initially null
        \Testo\Assert::null($prototype->getMethodRetry());

        // Act - Set method retry
        $prototype->setMethodRetry($methodRetry);

        // Assert
        \Testo\Assert::same($prototype->getMethodRetry(), $methodRetry);

        // Act - Set to null
        $prototype->setMethodRetry(null);

        // Assert
        \Testo\Assert::null($prototype->getMethodRetry());
    }

    #[\Testo\Test]
    public function testSetAndGetReturnType(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $returnType = new ReturnType('string');

        // Act & Assert - Initially null
        \Testo\Assert::null($prototype->getReturnType());

        // Act - Set return type
        $prototype->setReturnType($returnType);

        // Assert
        \Testo\Assert::same($prototype->getReturnType(), $returnType);

        // Act - Set to null
        $prototype->setReturnType(null);

        // Assert
        \Testo\Assert::null($prototype->getReturnType());
    }

    #[\Testo\Test]
    public function testAddAndGetQueryHandlers(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $queryDefinition = new QueryDefinition(
            'testQuery',
            'string',
            $this->reflectionMethod,
            'Test query description',
        );

        // Act & Assert - Initially empty
        \Testo\Assert::same($prototype->getQueryHandlers(), []);

        // Act - Add query handler
        $prototype->addQueryHandler($queryDefinition);

        // Assert
        $handlers = $prototype->getQueryHandlers();
        \Testo\Assert::count($handlers, 1);
        \Testo\Assert::array($handlers)->hasKeys('testQuery');
        \Testo\Assert::same($handlers['testQuery'], $queryDefinition);
    }

    #[\Testo\Test]
    public function testAddMultipleQueryHandlers(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $firstQuery = new QueryDefinition(
            'firstQuery',
            'string',
            $this->reflectionMethod,
            'First query',
        );
        $secondQuery = new QueryDefinition(
            'secondQuery',
            'int',
            $this->reflectionMethod,
            'Second query',
        );

        // Act
        $prototype->addQueryHandler($firstQuery);
        $prototype->addQueryHandler($secondQuery);

        // Assert
        $handlers = $prototype->getQueryHandlers();
        \Testo\Assert::count($handlers, 2);
        \Testo\Assert::array($handlers)->hasKeys('firstQuery')->hasKeys('secondQuery');
        \Testo\Assert::same($handlers['firstQuery'], $firstQuery);
        \Testo\Assert::same($handlers['secondQuery'], $secondQuery);
    }

    #[\Testo\Data\DataProvider('provideInvalidQueryNames')]
    #[\Testo\Test]
    public function testAddQueryHandlerThrowsExceptionForInvalidNames(string $invalidName): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $queryDefinition = new QueryDefinition(
            $invalidName,
            'string',
            $this->reflectionMethod,
            'Test query description',
        );

        // Assert (before Act for exceptions)
        \Testo\Expect::exception(\InvalidArgumentException::class);

        // Act
        $prototype->addQueryHandler($queryDefinition);
    }

    #[\Testo\Test]
    public function testAddAndGetSignalHandlers(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $signalDefinition = new SignalDefinition(
            'testSignal',
            HandlerUnfinishedPolicy::WarnAndAbandon,
            $this->reflectionMethod,
            'Test signal description',
        );

        // Act & Assert - Initially empty
        \Testo\Assert::same($prototype->getSignalHandlers(), []);

        // Act - Add signal handler
        $prototype->addSignalHandler($signalDefinition);

        // Assert
        $handlers = $prototype->getSignalHandlers();
        \Testo\Assert::count($handlers, 1);
        \Testo\Assert::array($handlers)->hasKeys('testSignal');
        \Testo\Assert::same($handlers['testSignal'], $signalDefinition);
    }

    #[\Testo\Test]
    public function testAddMultipleSignalHandlers(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $firstSignal = new SignalDefinition(
            'firstSignal',
            HandlerUnfinishedPolicy::WarnAndAbandon,
            $this->reflectionMethod,
            'First signal',
        );
        $secondSignal = new SignalDefinition(
            'secondSignal',
            HandlerUnfinishedPolicy::Abandon,
            $this->reflectionMethod,
            'Second signal',
        );

        // Act
        $prototype->addSignalHandler($firstSignal);
        $prototype->addSignalHandler($secondSignal);

        // Assert
        $handlers = $prototype->getSignalHandlers();
        \Testo\Assert::count($handlers, 2);
        \Testo\Assert::array($handlers)->hasKeys('firstSignal')->hasKeys('secondSignal');
        \Testo\Assert::same($handlers['firstSignal'], $firstSignal);
        \Testo\Assert::same($handlers['secondSignal'], $secondSignal);
    }

    #[\Testo\Data\DataProvider('provideInvalidSignalNames')]
    #[\Testo\Test]
    public function testAddSignalHandlerThrowsExceptionForInvalidNames(string $invalidName): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $signalDefinition = new SignalDefinition(
            $invalidName,
            HandlerUnfinishedPolicy::WarnAndAbandon,
            $this->reflectionMethod,
            'Test signal description',
        );

        // Assert (before Act for exceptions)
        \Testo\Expect::exception(\InvalidArgumentException::class);

        // Act
        $prototype->addSignalHandler($signalDefinition);
    }

    #[\Testo\Test]
    public function testAddAndGetUpdateHandlers(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $updateDefinition = new UpdateDefinition(
            'testUpdate',
            'Test update description',
            HandlerUnfinishedPolicy::WarnAndAbandon,
            'string',
            $this->reflectionMethod,
            null,
        );

        // Act & Assert - Initially empty
        \Testo\Assert::same($prototype->getUpdateHandlers(), []);

        // Act - Add update handler
        $prototype->addUpdateHandler($updateDefinition);

        // Assert
        $handlers = $prototype->getUpdateHandlers();
        \Testo\Assert::count($handlers, 1);
        \Testo\Assert::array($handlers)->hasKeys('testUpdate');
        \Testo\Assert::same($handlers['testUpdate'], $updateDefinition);
    }

    #[\Testo\Test]
    public function testAddMultipleUpdateHandlers(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $firstUpdate = new UpdateDefinition(
            'firstUpdate',
            'First update',
            HandlerUnfinishedPolicy::WarnAndAbandon,
            'string',
            $this->reflectionMethod,
            null,
        );
        $secondUpdate = new UpdateDefinition(
            'secondUpdate',
            'Second update',
            HandlerUnfinishedPolicy::Abandon,
            'int',
            $this->reflectionMethod,
            $this->reflectionMethod,
        );

        // Act
        $prototype->addUpdateHandler($firstUpdate);
        $prototype->addUpdateHandler($secondUpdate);

        // Assert
        $handlers = $prototype->getUpdateHandlers();
        \Testo\Assert::count($handlers, 2);
        \Testo\Assert::array($handlers)->hasKeys('firstUpdate')->hasKeys('secondUpdate');
        \Testo\Assert::same($handlers['firstUpdate'], $firstUpdate);
        \Testo\Assert::same($handlers['secondUpdate'], $secondUpdate);
    }

    #[\Testo\Data\DataProvider('provideInvalidUpdateNames')]
    #[\Testo\Test]
    public function testAddUpdateHandlerThrowsExceptionForInvalidNames(string $invalidName): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $updateDefinition = new UpdateDefinition(
            $invalidName,
            'Test update description',
            HandlerUnfinishedPolicy::WarnAndAbandon,
            'string',
            $this->reflectionMethod,
            null,
        );

        // Assert (before Act for exceptions)
        \Testo\Expect::exception(\InvalidArgumentException::class);

        // Act
        $prototype->addUpdateHandler($updateDefinition);
    }

    #[\Testo\Test]
    public function testAddAndGetValidateUpdateHandlers(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $validatorMethod = $this->reflectionMethod;

        // Act & Assert - Initially empty
        \Testo\Assert::same($prototype->getValidateUpdateHandlers(), []);

        // Act - Add validator
        $prototype->addValidateUpdateHandler('testValidator', $validatorMethod);

        // Assert
        $validators = $prototype->getValidateUpdateHandlers();
        \Testo\Assert::count($validators, 1);
        \Testo\Assert::array($validators)->hasKeys('testValidator');
        \Testo\Assert::same($validators['testValidator'], $validatorMethod);
    }

    #[\Testo\Test]
    public function testAddMultipleValidateUpdateHandlers(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $firstValidator = $this->reflectionMethod;
        $secondValidator = $this->reflectionClass->getMethod('testAddMultipleValidateUpdateHandlers');

        // Act
        $prototype->addValidateUpdateHandler('firstValidator', $firstValidator);
        $prototype->addValidateUpdateHandler('secondValidator', $secondValidator);

        // Assert
        $validators = $prototype->getValidateUpdateHandlers();
        \Testo\Assert::count($validators, 2);
        \Testo\Assert::array($validators)->hasKeys('firstValidator')->hasKeys('secondValidator');
        \Testo\Assert::same($validators['firstValidator'], $firstValidator);
        \Testo\Assert::same($validators['secondValidator'], $secondValidator);
    }

    #[\Testo\Test]
    public function testQueryHandlerOverwritesPreviousWithSameName(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $firstQuery = new QueryDefinition(
            'duplicateName',
            'string',
            $this->reflectionMethod,
            'First query',
        );
        $secondQuery = new QueryDefinition(
            'duplicateName',
            'int',
            $this->reflectionMethod,
            'Second query',
        );

        // Act
        $prototype->addQueryHandler($firstQuery);
        $prototype->addQueryHandler($secondQuery);

        // Assert
        $handlers = $prototype->getQueryHandlers();
        \Testo\Assert::count($handlers, 1);
        \Testo\Assert::same($handlers['duplicateName'], $secondQuery);
    }

    #[\Testo\Test]
    public function testSignalHandlerOverwritesPreviousWithSameName(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $firstSignal = new SignalDefinition(
            'duplicateName',
            HandlerUnfinishedPolicy::WarnAndAbandon,
            $this->reflectionMethod,
            'First signal',
        );
        $secondSignal = new SignalDefinition(
            'duplicateName',
            HandlerUnfinishedPolicy::Abandon,
            $this->reflectionMethod,
            'Second signal',
        );

        // Act
        $prototype->addSignalHandler($firstSignal);
        $prototype->addSignalHandler($secondSignal);

        // Assert
        $handlers = $prototype->getSignalHandlers();
        \Testo\Assert::count($handlers, 1);
        \Testo\Assert::same($handlers['duplicateName'], $secondSignal);
    }

    #[\Testo\Test]
    public function testUpdateHandlerOverwritesPreviousWithSameName(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $firstUpdate = new UpdateDefinition(
            'duplicateName',
            'First update',
            HandlerUnfinishedPolicy::WarnAndAbandon,
            'string',
            $this->reflectionMethod,
            null,
        );
        $secondUpdate = new UpdateDefinition(
            'duplicateName',
            'Second update',
            HandlerUnfinishedPolicy::Abandon,
            'int',
            $this->reflectionMethod,
            $this->reflectionMethod,
        );

        // Act
        $prototype->addUpdateHandler($firstUpdate);
        $prototype->addUpdateHandler($secondUpdate);

        // Assert
        $handlers = $prototype->getUpdateHandlers();
        \Testo\Assert::count($handlers, 1);
        \Testo\Assert::same($handlers['duplicateName'], $secondUpdate);
    }

    #[\Testo\Test]
    public function testValidateUpdateHandlerOverwritesPreviousWithSameName(): void
    {
        // Arrange
        $prototype = new WorkflowPrototype('TestWorkflow', null, $this->reflectionClass);
        $firstValidator = $this->reflectionMethod;
        $secondValidator = $this->reflectionClass->getMethod('testValidateUpdateHandlerOverwritesPreviousWithSameName');

        // Act
        $prototype->addValidateUpdateHandler('duplicateName', $firstValidator);
        $prototype->addValidateUpdateHandler('duplicateName', $secondValidator);

        // Assert
        $validators = $prototype->getValidateUpdateHandlers();
        \Testo\Assert::count($validators, 1);
        \Testo\Assert::same($validators['duplicateName'], $secondValidator);
    }

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        // Arrange (common setup)
        $this->reflectionClass = new \ReflectionClass(self::class);
        $this->reflectionMethod = $this->reflectionClass->getMethod(__FUNCTION__);
    }
}
