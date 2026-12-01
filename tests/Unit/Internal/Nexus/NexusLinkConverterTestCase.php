<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Nexus;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Common\V1\Link\WorkflowEvent;
use Temporal\Api\Common\V1\Link\WorkflowEvent\EventReference;
use Temporal\Api\Common\V1\Link\WorkflowEvent\RequestIdReference;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Internal\Nexus\NexusLinkConverter;
use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Nexus\Link as NexusLink;

#[CoversClass(NexusLinkConverter::class)]
final class NexusLinkConverterTestCase extends TestCase
{
    private const TYPE = NexusLinkConverter::TYPE_WORKFLOW_EVENT;
    private const HISTORY = 'temporal:///namespaces/n/workflows/w/r/history';

    public function testTypeWorkflowEventConstant(): void
    {
        self::assertSame('temporal.api.common.v1.Link.WorkflowEvent', NexusLinkConverter::TYPE_WORKFLOW_EVENT);
    }

    public function testDecodesWorkflowEventLink(): void
    {
        $uri = 'temporal:///namespaces/default/workflows/wf-123/run-456/history'
            . '?referenceType=EventReference&eventID=42&eventType=EVENT_TYPE_NEXUS_OPERATION_STARTED';

        $result = NexusLinkConverter::toProtoLinks([new NexusLink($uri, self::TYPE)]);

        self::assertCount(1, $result);
        $event = $result[0]->getWorkflowEvent();
        self::assertSame('default', $event->getNamespace());
        self::assertSame('wf-123', $event->getWorkflowId());
        self::assertSame('run-456', $event->getRunId());
        self::assertSame(42, (int) $event->getEventRef()->getEventId());
        self::assertSame(EventType::EVENT_TYPE_NEXUS_OPERATION_STARTED, $event->getEventRef()->getEventType());
    }

    public static function eventReferenceQueries(): iterable
    {
        yield 'screaming case' => ['eventID=1&eventType=EVENT_TYPE_WORKFLOW_EXECUTION_STARTED', 1, EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED];
        yield 'pascal case' => ['eventID=7&eventType=WorkflowExecutionStarted', 7, EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED];
        yield 'pascal case nexus event' => ['eventType=NexusOperationScheduled', 0, EventType::EVENT_TYPE_NEXUS_OPERATION_SCHEDULED];
        yield 'without event id' => ['eventType=EVENT_TYPE_NEXUS_OPERATION_STARTED', 0, EventType::EVENT_TYPE_NEXUS_OPERATION_STARTED];
    }

    #[DataProvider('eventReferenceQueries')]
    public function testDecodesEventReference(string $query, int $eventId, int $eventType): void
    {
        $uri = self::HISTORY . '?referenceType=EventReference&' . $query;

        $eventRef = NexusLinkConverter::toProtoLinks([new NexusLink($uri, self::TYPE)])[0]
            ->getWorkflowEvent()
            ->getEventRef();

        self::assertSame($eventId, (int) $eventRef->getEventId());
        self::assertSame($eventType, $eventRef->getEventType());
    }

    public static function requestIdReferenceQueries(): iterable
    {
        yield 'screaming case' => [
            'requestID=req-abc&eventType=EVENT_TYPE_WORKFLOW_EXECUTION_STARTED',
            'req-abc',
            EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED,
        ];
        yield 'pascal case' => [
            'requestID=req-1&eventType=WorkflowExecutionOptionsUpdated',
            'req-1',
            EventType::EVENT_TYPE_WORKFLOW_EXECUTION_OPTIONS_UPDATED,
        ];
        yield 'without request id' => [
            'eventType=EVENT_TYPE_WORKFLOW_EXECUTION_STARTED',
            '',
            EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED,
        ];
    }

    #[DataProvider('requestIdReferenceQueries')]
    public function testDecodesRequestIdReference(string $query, string $requestId, int $eventType): void
    {
        $uri = self::HISTORY . '?referenceType=RequestIdReference&' . $query;

        $ref = NexusLinkConverter::toProtoLinks([new NexusLink($uri, self::TYPE)])[0]
            ->getWorkflowEvent()
            ->getRequestIdRef();

        self::assertSame($requestId, $ref->getRequestId());
        self::assertSame($eventType, $ref->getEventType());
    }

    public function testDecodeKeepsWorkflowEventLinksOnly(): void
    {
        $query = '?referenceType=EventReference&eventID=1&eventType=EVENT_TYPE_WORKFLOW_EXECUTION_STARTED';

        $result = NexusLinkConverter::toProtoLinks([
            new NexusLink('temporal:///namespaces/n/workflows/w/r/history' . $query, self::TYPE),
            new NexusLink('https://custom/abc', 'custom.tracking'),
            new NexusLink('temporal:///namespaces/n/workflows/w2/r2/history' . $query, self::TYPE),
        ]);

        self::assertCount(2, $result);
        self::assertSame('w', $result[0]->getWorkflowEvent()->getWorkflowId());
        self::assertSame('w2', $result[1]->getWorkflowEvent()->getWorkflowId());
    }

    public function testDecodesEscapedPathSegments(): void
    {
        $uri = 'temporal:///namespaces/ns%20with%20space/workflows/wf%2Fslash/run-1/history'
            . '?referenceType=EventReference&eventID=1&eventType=EVENT_TYPE_WORKFLOW_EXECUTION_STARTED';

        $event = NexusLinkConverter::toProtoLinks([new NexusLink($uri, self::TYPE)])[0]->getWorkflowEvent();

        self::assertSame('ns with space', $event->getNamespace());
        self::assertSame('wf/slash', $event->getWorkflowId());
    }

    public static function invalidUris(): iterable
    {
        $started = '&eventType=EVENT_TYPE_WORKFLOW_EXECUTION_STARTED';
        $eventRef = self::HISTORY . '?referenceType=EventReference';

        yield 'bad scheme' => [
            'https:///namespaces/n/workflows/w/r/history?referenceType=EventReference' . $started,
            'Nexus link URI scheme must be "temporal", got "https" in "https:///namespaces/n/workflows/w/r/history?referenceType=EventReference' . $started . '"',
        ];
        yield 'malformed path' => [
            'temporal:///workflows/w/r/history?referenceType=EventReference' . $started,
            'Nexus link URI path does not match /namespaces/{ns}/workflows/{wf}/{run}/history: "/workflows/w/r/history"',
        ];
        yield 'unknown reference type' => [
            self::HISTORY . '?referenceType=NotARealType' . $started,
            'unknown referenceType "NotARealType" in Nexus link URI "' . self::HISTORY . '?referenceType=NotARealType' . $started . '"',
        ];
        yield 'non-numeric event id' => [
            $eventRef . '&eventID=abc' . $started,
            'eventID is not an integer in Nexus link URI "' . $eventRef . '&eventID=abc' . $started . '"',
        ];
        foreach (['EVENT_TYPE_DOES_NOT_EXIST', 'WorkflowDoesNotExist', 'workflowExecutionStarted', ''] as $eventType) {
            $uri = $eventRef . '&eventType=' . $eventType;
            yield "unknown event type \"{$eventType}\"" => [
                $uri,
                'unknown EventType "' . $eventType . '" in Nexus link URI "' . $uri . '"',
            ];
        }
    }

    #[DataProvider('invalidUris')]
    public function testDecodeRejectsInvalidUri(string $uri, string $message): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage($message);
        NexusLinkConverter::toProtoLinks([new NexusLink($uri, self::TYPE)]);
    }

    public static function encodedEvents(): iterable
    {
        $base = 'temporal:///namespaces/ns/workflows/wf-id/run-id/history';

        yield 'event reference' => [
            self::event('ns', 'wf-id', 'run-id', eventRef: self::eventRef(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED, 1)),
            $base . '?referenceType=EventReference&eventID=1&eventType=WorkflowExecutionStarted',
        ];
        yield 'event reference without event id' => [
            self::event('ns', 'wf-id', 'run-id', eventRef: self::eventRef(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED)),
            $base . '?referenceType=EventReference&eventType=WorkflowExecutionStarted',
        ];
        yield 'request id reference' => [
            self::event('ns', 'wf-id', 'run-id', requestIdRef: self::requestIdRef('random-request-id', EventType::EVENT_TYPE_WORKFLOW_EXECUTION_OPTIONS_UPDATED)),
            $base . '?referenceType=RequestIdReference&requestID=random-request-id&eventType=WorkflowExecutionOptionsUpdated',
        ];
        yield 'slash in workflow id' => [
            self::event('ns', 'wf-id/', 'run-id', eventRef: self::eventRef(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED, 1)),
            'temporal:///namespaces/ns/workflows/wf-id%2F/run-id/history?referenceType=EventReference&eventID=1&eventType=WorkflowExecutionStarted',
        ];
        yield 'angle bracket in workflow id' => [
            self::event('ns', 'wf-id>', 'run-id', eventRef: self::eventRef(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED, 1)),
            'temporal:///namespaces/ns/workflows/wf-id%3E/run-id/history?referenceType=EventReference&eventID=1&eventType=WorkflowExecutionStarted',
        ];
    }

    #[DataProvider('encodedEvents')]
    public function testEncodesWorkflowEvent(WorkflowEvent $event, string $uri): void
    {
        $link = NexusLinkConverter::workflowEventToNexusLink($event);

        self::assertSame(self::TYPE, $link->type);
        self::assertSame($uri, $link->uri);
    }

    public static function roundTripEvents(): iterable
    {
        yield 'event reference' => [
            self::event('ns', 'wf', 'run', eventRef: self::eventRef(EventType::EVENT_TYPE_NEXUS_OPERATION_STARTED, 42)),
        ];
        yield 'event reference without event id' => [
            self::event('default', 'wf-x', 'run-y', eventRef: self::eventRef(EventType::EVENT_TYPE_NEXUS_OPERATION_SCHEDULED)),
        ];
        yield 'request id reference' => [
            self::event('ns space', 'wf/with/slash', 'run-1', requestIdRef: self::requestIdRef('rid-1', EventType::EVENT_TYPE_WORKFLOW_EXECUTION_OPTIONS_UPDATED)),
        ];
    }

    #[DataProvider('roundTripEvents')]
    public function testEncodedEventDecodesToSameEvent(WorkflowEvent $event): void
    {
        $link = NexusLinkConverter::workflowEventToNexusLink($event);
        $decoded = NexusLinkConverter::toProtoLinks([$link])[0]->getWorkflowEvent();

        self::assertSame($event->serializeToJsonString(), $decoded->serializeToJsonString());
    }

    public function testEncoderRejectsEmptyWorkflowEvent(): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage('WorkflowEvent must have either event_ref or request_id_ref set');
        NexusLinkConverter::workflowEventToNexusLink(self::event('ns', 'wf', 'run'));
    }

    public function testEncoderRejectsUnknownEventTypeEnumValue(): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage('unknown EventType enum value 99999 in WorkflowEvent (workflow_id="wf")');
        NexusLinkConverter::workflowEventToNexusLink(self::event('ns', 'wf', 'run', eventRef: self::eventRef(99999)));
    }

    public function testToNexusProtoLinksPassesUrlAndTypeThrough(): void
    {
        $eventUri = self::HISTORY . '?referenceType=EventReference&eventType=WorkflowExecutionStarted';

        $result = NexusLinkConverter::toNexusProtoLinks([
            new NexusLink('https://example.com/x', 'custom.user.type'),
            new NexusLink($eventUri, self::TYPE),
        ]);

        self::assertCount(2, $result);
        self::assertSame('https://example.com/x', $result[0]->getUrl());
        self::assertSame('custom.user.type', $result[0]->getType());
        self::assertSame($eventUri, $result[1]->getUrl());
        self::assertSame(self::TYPE, $result[1]->getType());
    }

    public function testToNexusProtoLinksReturnsEmptyArrayForEmptyInput(): void
    {
        self::assertSame([], NexusLinkConverter::toNexusProtoLinks([]));
    }

    private static function event(
        string $namespace,
        string $workflowId,
        string $runId,
        ?EventReference $eventRef = null,
        ?RequestIdReference $requestIdRef = null,
    ): WorkflowEvent {
        $event = (new WorkflowEvent())
            ->setNamespace($namespace)
            ->setWorkflowId($workflowId)
            ->setRunId($runId);
        if ($eventRef !== null) {
            $event->setEventRef($eventRef);
        }
        if ($requestIdRef !== null) {
            $event->setRequestIdRef($requestIdRef);
        }
        return $event;
    }

    private static function eventRef(int $eventType, ?int $eventId = null): EventReference
    {
        $ref = (new EventReference())->setEventType($eventType);
        if ($eventId !== null) {
            $ref->setEventId($eventId);
        }
        return $ref;
    }

    private static function requestIdRef(string $requestId, int $eventType): RequestIdReference
    {
        return (new RequestIdReference())->setRequestId($requestId)->setEventType($eventType);
    }
}
