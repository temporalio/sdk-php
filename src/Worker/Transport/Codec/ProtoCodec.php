<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Worker\Transport\Codec;

use Temporal\DataConverter\DataConverterInterface;
use Temporal\Exception\ProtocolException;
use RoadRunner\Temporal\DTO\V1\Frame;
use Temporal\Worker\Transport\Codec\ProtoCodec\Decoder;
use Temporal\Worker\Transport\Codec\ProtoCodec\Encoder;
use Temporal\Worker\Transport\Command\CommandInterface;
use Temporal\Worker\Transport\Command\Server\TickInfo;

/**
 * @codeCoverageIgnore tested via roadrunner-temporal repository.
 */
final class ProtoCodec implements CodecInterface
{
    private Decoder $parser;
    private Encoder $encoder;
    private \DateTimeZone $hostTimeZone;

    public function __construct(DataConverterInterface $dataConverter)
    {
        $this->parser = new Decoder($dataConverter);
        $this->encoder = new Encoder($dataConverter);
        $this->hostTimeZone = new \DateTimeZone(\date_default_timezone_get());
    }

    public function encode(iterable $commands): string
    {
        try {
            $frame = new Frame();

            $messages = [];
            foreach ($commands as $command) {
                \assert($command instanceof CommandInterface);
                $messages[] = $this->encoder->encode($command);
            }

            $frame->setMessages($messages);

            return $frame->serializeToString();
        } catch (\Throwable $e) {
            throw new ProtocolException($e->getMessage(), $e->getCode(), $e);
        }
    }

    public function decode(string $batch, array $headers = []): iterable
    {
        try {
            $frame = new Frame();
            $frame->mergeFromString($batch);

            $tickTime = null;
            $time = null;
            foreach ($frame->getMessages() as $msg) {
                $messageTickTime = $headers['tickTime'] ?? $msg->getTickTime();
                if ($time === null || $messageTickTime === '' || $messageTickTime !== $tickTime) {
                    $time = (new \DateTimeImmutable($messageTickTime))->setTimezone($this->hostTimeZone);
                    $tickTime = $messageTickTime;
                }

                /** @psalm-suppress ArgumentTypeCoercion */
                $info = new TickInfo(
                    time: $time,
                    historyLength: (int) ($headers['history_length'] ?? $msg->getHistoryLength()),
                    historySize: (int) ($headers['history_size'] ?? $msg->getHistorySize()),
                    continueAsNewSuggested: (bool) ($headers['continue_as_new_suggested'] ?? $msg->getContinueAsNewSuggested()),
                    isReplaying: (bool) ($headers['replay'] ?? $msg->getReplay()),
                );

                yield $this->parser->decode($msg, $info, $headers);
            }
        } catch (\Throwable $e) {
            throw new ProtocolException($e->getMessage(), $e->getCode(), $e);
        }
    }
}
