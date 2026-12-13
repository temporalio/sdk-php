<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use Psr\Log\LoggerInterface;
use Psr\Log\LogLevel;
use Temporal\Internal\Workflow\Logger;
use Temporal\Workflow;
use Temporal\Workflow\ScopedContextInterface;

#[\Testo\Codecov\Covers(Logger::class)]
final class LoggerTestCase
{
    private LoggerInterface&\JMac\Testing\DoubleInterface $decoratedLogger;
    private Logger $logger;
    private ScopedContextInterface&\JMac\Testing\DoubleInterface $scopedContext;

    #[\Testo\Test]
    public function testAddsTaskQueueToContext(): void
    {
        $this->setReplayState(false);

        $taskQueue = 'test-queue';
        $this->logger = new Logger($this->decoratedLogger, true, $taskQueue);

        $this->decoratedLogger->expects('log')->times(1)->with(LogLevel::INFO, 'Test message', ['task_queue' => $taskQueue, 'test' => 'value'], \JMac\Testing\Matching\Argument::remaining());

        $this->logger->log(LogLevel::INFO, 'Test message', ['test' => 'value']);
    }

    #[\Testo\Test]
    public function testSkipsLoggingDuringReplayWhenNotEnabled(): void
    {
        $this->setReplayState(true);

        $this->logger = new Logger($this->decoratedLogger, false, 'test-queue');

        $this->decoratedLogger->expects('log')->never();

        $this->logger->log(LogLevel::INFO, 'This message should be skipped');
    }

    #[\Testo\Test]
    public function testLogsInReplayWhenEnabled(): void
    {
        $this->setReplayState(true);

        $this->logger = new Logger($this->decoratedLogger, true, 'test-queue');

        $this->decoratedLogger->expects('log')->times(1)->with(LogLevel::INFO, 'This message should be logged', \JMac\Testing\Matching\Argument::remaining());

        $this->logger->log(LogLevel::INFO, 'This message should be logged');
    }

    #[\Testo\Test]
    public function testNotInReplayAlwaysLogs(): void
    {
        $this->setReplayState(false);

        // loggingInReplay is false, but since we're not replaying, it should log anyway
        $this->logger = new Logger($this->decoratedLogger, false, 'test-queue');

        $this->decoratedLogger->expects('log')->times(1)->with(LogLevel::INFO, 'This message should be logged', \JMac\Testing\Matching\Argument::remaining());

        $this->logger->log(LogLevel::INFO, 'This message should be logged');
    }

    #[\Testo\Test]
    public function testLogLevelMethods(): void
    {
        $this->setReplayState(false);
        $this->logger = new Logger($this->decoratedLogger, true, 'test-queue');

        $logLevels = [
            'emergency', 'alert', 'critical', 'error',
            'warning', 'notice', 'info', 'debug',
        ];

        foreach ($logLevels as $level) {
            $this->decoratedLogger->expects($level)->times(1)->with("Test $level message", ['task_queue' => 'test-queue'], \JMac\Testing\Matching\Argument::remaining());

            $this->logger->$level("Test $level message");
        }
    }

    #[\Testo\Test]
    public function testAcceptsStringableObject(): void
    {
        $this->setReplayState(false);
        $this->logger = new Logger($this->decoratedLogger, true, 'test-queue');

        $stringable = new class implements \Stringable {
            public function __toString(): string
            {
                return 'Stringable message';
            }
        };

        $this->decoratedLogger->expects('info')->times(1)->with($stringable, ['task_queue' => 'test-queue'], \JMac\Testing\Matching\Argument::remaining());

        $this->logger->info($stringable);
    }

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->decoratedLogger = \JMac\Testing\Double::for(LoggerInterface::class);
        $this->scopedContext = \JMac\Testing\Double::for(ScopedContextInterface::class);
        Workflow::setCurrentContext($this->scopedContext);
    }

    #[\Testo\Lifecycle\AfterTest]
    protected function tearDown(): void
    {
        Workflow::setCurrentContext(null);
    }

    /**
     * Helper method to set the replay state in the workflow context
     */
    private function setReplayState(bool $isReplaying): void
    {
        $this->scopedContext->allows('isReplaying')->returns($isReplaying);

        // Set the mocked context as the current Workflow context
        $reflectionClass = new \ReflectionClass(Workflow::class);
        $method = $reflectionClass->getMethod('setCurrentContext');
        $method->invoke(null, $this->scopedContext);
    }
}
