<?php

declare(strict_types=1);

namespace Temporal\Testing\Replay;

use Temporal\Testing\Transcript\RecordingHost;
use Temporal\Testing\Transcript\TranscriptLine;
use Temporal\Testing\Transcript\TranscriptSection;
use Temporal\Worker\Transport\Command\Client\Request;
use Temporal\Worker\Transport\CommandBatch;
use Temporal\Worker\Transport\HostConnectionInterface;

final class RecordedRoadRunner implements HostConnectionInterface
{
    /** @var list<string> */
    public array $outputs = [];

    private int $next = 0;

    /**
     * @param list<array{string, string}> $batches
     */
    public function __construct(
        private readonly array $batches,
        private readonly int $lastRequestId,
    ) {}

    /**
     * @param iterable<TranscriptLine> $lines
     */
    public static function fromTranscript(iterable $lines, int $processId): self
    {
        $lastRequestId = null;
        $batches = [];
        foreach ($lines as $line) {
            if ($line->processId !== $processId) {
                continue;
            }
            if ($line->section === TranscriptSection::META && $line->getAttribute('event') === RecordingHost::REQUEST_ID_BASE) {
                $lastRequestId = (int) $line->getAttribute('last_request_id');
                $batches = [];
                continue;
            }
            if ($line->section !== TranscriptSection::WIRE_INBOUND) {
                continue;
            }
            if (!isset($line->payload['frame'])) {
                throw new \RuntimeException("The inbound frame #{$line->sequence} has no raw bytes");
            }
            $batches[] = [\base64_decode($line->payload['frame']), \json_encode($line->payload['headers'] ?? [], \JSON_THROW_ON_ERROR)];
        }
        if ($lastRequestId === null) {
            throw new \RuntimeException("The transcript has no host recording of the process $processId");
        }

        return new self($batches, $lastRequestId);
    }

    public function waitBatch(): ?CommandBatch
    {
        if ($this->next === 0) {
            Request::resetLastId($this->lastRequestId);
        }
        $batch = $this->batches[$this->next++] ?? null;
        if ($batch === null) {
            return null;
        }

        return new CommandBatch($batch[0], \json_decode($batch[1], true));
    }

    public function send(string $frame): void
    {
        $this->outputs[] = $frame;
    }

    public function error(\Throwable $error): void
    {
        throw $error;
    }
}
