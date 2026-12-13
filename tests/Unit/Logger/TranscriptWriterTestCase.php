<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Logger;

use RoadRunner\Temporal\DTO\V1\Frame;
use RoadRunner\Temporal\DTO\V1\Message;
use Temporal\Api\Common\V1\Header;
use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Common\V1\Payloads;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Testing\Transcript\MalformedTranscriptException;
use Temporal\Testing\Transcript\TranscriptLine;
use Temporal\Testing\Transcript\TranscriptReader;
use Temporal\Testing\Transcript\TranscriptSection;
use Temporal\Testing\Transcript\TranscriptWriter;
use Temporal\Testing\Transcript\WireFrameDecoder;

#[\Testo\Codecov\Covers(TranscriptWriter::class)]
#[\Testo\Codecov\Covers(WireFrameDecoder::class)]
final class TranscriptWriterTestCase
{
    use TranscriptTestSupport;

    #[\Testo\Test]
    public function testWriteLogProducesParseableLine(): void
    {
        $writer = new TranscriptWriter($this->directory . '/log.log');
        $writer->writeLog('info', 'hello world', ['key' => 'value']);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $logs = $reader->findBySection(TranscriptSection::LOG);
        \Testo\Assert::count($logs, 1);
        \Testo\Assert::same($logs[0]->attributes['level'], 'info');
        \Testo\Assert::same($logs[0]->attributes['message'], 'hello world');
        \Testo\Assert::same($logs[0]->payload, ['key' => 'value']);
    }

    #[\Testo\Test]
    public function testMultiLineContextIsEscapedOnOneLine(): void
    {
        $writer = new TranscriptWriter($this->directory . '/log.log');
        $writer->writeLog('warning', "line1\nline2\rline3", []);
        $writer->flush();

        $raw = \file_get_contents($writer->getPath());
        $bodyLines = \array_values(\array_filter(\explode("\n", $raw), static fn(string $line): bool => $line !== ''));
        $logLine = null;
        foreach ($bodyLines as $line) {
            if (\str_contains($line, '"section":"LOG"')) {
                $logLine = $line;
                break;
            }
        }
        \Testo\Assert::notNull($logLine);
        \Testo\Assert::string($logLine)->notContains("\n")->contains('line1\\nline2\\rline3');
    }

    #[\Testo\Test]
    public function testWriteWireRoundTripsFrameBytes(): void
    {
        $writer = new TranscriptWriter($this->directory . '/wire.log');
        $frame = '{"command":"InvokeActivity","payloads":["abc"]}';
        $writer->writeWireInbound($frame, ['tickTime' => '2026-05-13'], 42);
        $writer->writeWireOutbound($frame, 42, 1);
        $writer->writeWireOutbound($frame, 42, 2);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $inbound = $reader->findBySection(TranscriptSection::WIRE_INBOUND);
        $outbound = $reader->findBySection(TranscriptSection::WIRE_OUTBOUND);
        \Testo\Assert::count($inbound, 1);
        \Testo\Assert::count($outbound, 2);
        \Testo\Assert::same($inbound[0]->attributes['inbound_batch_id'], 42);
        \Testo\Assert::same($inbound[0]->attributes['bytes'], \strlen($frame));
        \Testo\Assert::same($inbound[0]->payload['headers'], ['tickTime' => '2026-05-13']);
        \Testo\Assert::same($outbound[0]->attributes['inbound_batch_id'], 42);
        \Testo\Assert::same($outbound[0]->attributes['outbound_seq'], 1);
        \Testo\Assert::same($outbound[1]->attributes['outbound_seq'], 2);
        $decoded = $inbound[0]->payload['body']['value'] ?? null;
        \Testo\Assert::array($decoded);
        \Testo\Assert::same($decoded['command'], 'InvokeActivity');
    }

    #[\Testo\Test]
    public function testWriteWireDecodesTemporalProtobufFrame(): void
    {
        $jsonPayload = (new Payload())
            ->setMetadata(['encoding' => 'json/plain'])
            ->setData('{"hello":"world","n":7}');
        $nullPayload = (new Payload())
            ->setMetadata(['encoding' => 'binary/null'])
            ->setData('');
        $headerPayload = (new Payload())
            ->setMetadata(['encoding' => 'json/plain'])
            ->setData('"trace-id"');

        $message = new Message();
        $message->setId(42);
        $message->setCommand('StartWorkflow');
        $message->setOptions('{"name":"Demo","attempt":1}');
        $message->setPayloads((new Payloads())->setPayloads([$jsonPayload, $nullPayload]));
        $message->setHeader((new Header())->setFields(['traceId' => $headerPayload]));
        $message->setHistoryLength(3);
        $message->setHistorySize(375);
        $message->setRunId('run-1');
        $message->setTaskQueue('default');
        $message->setReplay(true);

        $frame = (new Frame())->setMessages([$message])->serializeToString();

        $writer = new TranscriptWriter($this->directory . '/proto-wire.log');
        $writer->writeWireInbound($frame, ['tickTime' => '2026-05-26'], 7);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $inbound = $reader->findBySection(TranscriptSection::WIRE_INBOUND);
        \Testo\Assert::count($inbound, 1);
        \Testo\Assert::same($inbound[0]->attributes['bytes'], \strlen($frame));

        $body = $inbound[0]->payload['body'];
        \Testo\Assert::same($body['encoding'], 'temporal-frame');
        \Testo\Assert::count($body['messages'], 1);
        $decoded = $body['messages'][0];

        \Testo\Assert::same($decoded['id'], '42');
        \Testo\Assert::same($decoded['command'], 'StartWorkflow');
        \Testo\Assert::same($decoded['options'], ['name' => 'Demo', 'attempt' => 1]);
        \Testo\Assert::same($decoded['history_length'], '3');
        \Testo\Assert::same($decoded['history_size'], '375');
        \Testo\Assert::same($decoded['run_id'], 'run-1');
        \Testo\Assert::same($decoded['task_queue'], 'default');
        \Testo\Assert::true($decoded['replay']);

        \Testo\Assert::count($decoded['payloads'], 2);
        \Testo\Assert::same($decoded['payloads'][0], ['hello' => 'world', 'n' => 7]);
        \Testo\Assert::null($decoded['payloads'][1]);

        \Testo\Assert::same($decoded['header'], ['traceId' => 'trace-id']);
    }

    #[\Testo\Test]
    public function testWriteWireDecodesFailureAndPreservesNonUtf8Payload(): void
    {
        $cause = (new Failure())
            ->setMessage('inner')
            ->setSource('PHP_SDK')
            ->setStackTrace("at foo\nat bar");
        $failure = (new Failure())
            ->setMessage('Should not be called')
            ->setSource('PHP_SDK')
            ->setStackTrace('#0 outer')
            ->setCause($cause);

        $binaryPayload = (new Payload())
            ->setMetadata(['encoding' => 'binary/plain'])
            ->setData("\x00\xff\x01\x02non-utf8");

        $message = (new Message())
            ->setCommand('CompleteWorkflow')
            ->setFailure($failure)
            ->setPayloads((new Payloads())->setPayloads([$binaryPayload]));

        $frame = (new Frame())->setMessages([$message])->serializeToString();

        $writer = new TranscriptWriter($this->directory . '/proto-failure.log');
        $writer->writeWireOutbound($frame, 1, 1);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $outbound = $reader->findBySection(TranscriptSection::WIRE_OUTBOUND);
        \Testo\Assert::count($outbound, 1);

        $decoded = $outbound[0]->payload['body']['messages'][0];
        \Testo\Assert::same($decoded['command'], 'CompleteWorkflow');
        \Testo\Assert::same($decoded['failure']['message'], 'Should not be called');
        \Testo\Assert::same($decoded['failure']['source'], 'PHP_SDK');
        \Testo\Assert::same($decoded['failure']['stack_trace'], '#0 outer');
        \Testo\Assert::same($decoded['failure']['cause']['message'], 'inner');
        \Testo\Assert::array($decoded['failure']['cause'])->doesNotHaveKeys('cause');
        \Testo\Assert::array($decoded)->doesNotHaveKeys('id')->doesNotHaveKeys('replay');

        $fallback = $decoded['payloads'][0];
        \Testo\Assert::same($fallback['metadata'], ['encoding' => 'binary/plain']);
        \Testo\Assert::same($fallback['data']['encoding'], 'base64');
        \Testo\Assert::same(\base64_decode($fallback['data']['value']), "\x00\xff\x01\x02non-utf8");
    }

    #[\Testo\Test]
    public function testWriteWireFallsBackToBase64ForUnparseableBinaryFrame(): void
    {
        $frame = "\x00\xff\x01\xfa\xfb\xfc";
        $writer = new TranscriptWriter($this->directory . '/garbage.log');
        $writer->writeWireInbound($frame, [], 1);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $inbound = $reader->findBySection(TranscriptSection::WIRE_INBOUND);
        \Testo\Assert::count($inbound, 1);
        $body = $inbound[0]->payload['body'];
        \Testo\Assert::same($body['encoding'], 'raw');
        \Testo\Assert::same(\base64_decode($body['preview_base64']), $frame);
    }

    #[\Testo\Test]
    public function testWriteExceptionCarriesClassAndTrace(): void
    {
        $writer = new TranscriptWriter($this->directory . '/exc.log');
        $writer->writeException('activity_throw', ['attempt' => 2], new \RuntimeException('boom'));
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $exceptions = $reader->findBySection(TranscriptSection::EXCEPTION);
        \Testo\Assert::count($exceptions, 1);
        \Testo\Assert::same($exceptions[0]->attributes['phase'], 'activity_throw');
        \Testo\Assert::same($exceptions[0]->attributes['attempt'], 2);
        \Testo\Assert::same($exceptions[0]->payload['class'], \RuntimeException::class);
        \Testo\Assert::same($exceptions[0]->payload['message'], 'boom');
        \Testo\Assert::notSame($exceptions[0]->payload['trace'], '');
    }

    #[\Testo\Test]
    public function testWriteFatalCarriesThrowableMetadata(): void
    {
        $writer = new TranscriptWriter($this->directory . '/fatal.log');
        $writer->writeFatal(new \Error('boom'));
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $fatal = $reader->findBySection(TranscriptSection::FATAL);
        \Testo\Assert::count($fatal, 1);
        \Testo\Assert::same($fatal[0]->attributes['class'], \Error::class);
        \Testo\Assert::same($fatal[0]->payload['message'], 'boom');
    }

    #[\Testo\Test]
    public function testWriteHistoryEventSerializesProtoJson(): void
    {
        $writer = new TranscriptWriter($this->directory . '/history.log');
        $writer->writeHistoryEvent('wf-1', 'run-1', ['event_id' => 5, 'event_type' => 'ActivityTaskScheduled'], '{"event":"abc"}');
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $history = $reader->findBySection(TranscriptSection::HISTORY);
        \Testo\Assert::count($history, 1);
        \Testo\Assert::same($history[0]->attributes['workflow_id'], 'wf-1');
        \Testo\Assert::same($history[0]->attributes['event_id'], 5);
        \Testo\Assert::same($history[0]->attributes['event_type'], 'ActivityTaskScheduled');
        \Testo\Assert::same($history[0]->payload['attrs'], '{"event":"abc"}');
    }

    #[\Testo\Test]
    public function testEveryLineCarriesPidAndIsoTimestamp(): void
    {
        $writer = new TranscriptWriter($this->directory . '/all.log');
        $writer->writeLog('info', 'one', []);
        $writer->writeMeta('event_two', ['k' => 'v']);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $lines = $reader->getLines();
        \Testo\Assert::numeric(\count($lines))->greaterThanOrEqual(2);
        $processId = \getmypid();
        foreach ($lines as $line) {
            \Testo\Assert::same($line->processId, $processId);
            \Testo\Assert::notNull($line->timestamp);
        }
    }

    #[\Testo\Test]
    public function testConcurrentWritersUnderLockExProduceWellFormedLines(): void
    {
        $path = $this->directory . '/concurrent.log';
        $childCount = 4;
        $writesPerChild = 50;
        $baseDir = \dirname(__DIR__, 3);
        $autoloadPath = \var_export($baseDir . '/vendor/autoload.php', true);
        $childPaths = [];
        /** @var list<array{process: resource, stderr: resource, index: int}> $processes */
        $processes = [];
        for ($i = 0; $i < $childCount; $i++) {
            $script = $this->directory . "/child-{$i}.php";
            \file_put_contents($script, <<<PHP
                <?php
                require {$autoloadPath};
                \$writer = new \\Temporal\\Testing\\Transcript\\TranscriptWriter('{$path}');
                for (\$j = 0; \$j < {$writesPerChild}; \$j++) {
                    \$writer->writeLog('info', "child-{$i}-write-\$j", []);
                }
                \$writer->flush();
                PHP);
            $childPaths[] = $script;
            $process = \proc_open([\PHP_BINARY, $script], [
                0 => ['pipe', 'r'],
                1 => ['pipe', 'w'],
                2 => ['pipe', 'w'],
            ], $pipes);
            if (!\is_resource($process)) {
                \Testo\Assert::fail("proc_open failed for child {$i}");
            }
            \fclose($pipes[0]);
            \fclose($pipes[1]);
            $processes[] = ['process' => $process, 'stderr' => $pipes[2], 'index' => $i];
        }
        foreach ($processes as $entry) {
            $stderr = \stream_get_contents($entry['stderr']);
            \fclose($entry['stderr']);
            $exitCode = \proc_close($entry['process']);
            if ($exitCode !== 0) {
                \Testo\Assert::fail(\sprintf(
                    "child %d exited with %d; stderr:\n%s",
                    $entry['index'],
                    $exitCode,
                    (string) $stderr,
                ));
            }
        }
        foreach ($childPaths as $script) {
            @\unlink($script);
        }
        $reader = new TranscriptReader($this->directory);
        $logs = $reader->findBySection(TranscriptSection::LOG);
        \Testo\Assert::same(\count($logs), $childCount * $writesPerChild);
        foreach ($logs as $line) {
            \Testo\Assert::string((string) $line->attributes['message'])->startsWith('child-');
        }
    }

    #[\Testo\Test]
    public function testReaderRejectsMalformedLine(): void
    {
        $path = $this->directory . '/bad.log';
        \file_put_contents($path, "this line does not match the schema\n");
        $reader = new TranscriptReader($this->directory);

        \Testo\Expect::exception(MalformedTranscriptException::class);
        $reader->getLines();
    }

    #[\Testo\Test]
    public function testReaderIncludesRotatedLogFiles(): void
    {
        $writer = new TranscriptWriter($this->directory . '/rotated.log');
        $writer->writeLog('info', 'pre-rotation', []);
        $writer->flush();
        \rename($this->directory . '/rotated.log', $this->directory . '/rotated.log.1');

        $writer = new TranscriptWriter($this->directory . '/rotated.log');
        $writer->writeLog('info', 'post-rotation', []);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $messages = \array_map(
            static fn($line): string => (string) $line->attributes['message'],
            $reader->findBySection(TranscriptSection::LOG),
        );
        \Testo\Assert::contains($messages, 'pre-rotation');
        \Testo\Assert::contains($messages, 'post-rotation');
    }
}
